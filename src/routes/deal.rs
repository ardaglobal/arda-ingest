use axum::{
    extract::{Path, State},
    Json,
};
use chrono::Utc;
use serde_json::Value;
use std::sync::Arc;
use std::{fs::OpenOptions, io::Write};
use tracing::{debug, info};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::deal_extraction::{
        ConfirmDealRequest, ConfirmDealResponse, DealPreviewDocumentPreview, DealPreviewResponse,
    },
    models::{
        collateral::CollateralQuery, collateral_item::CollateralItemQuery, covenant::CovenantQuery,
    },
    state::AppState,
};

// #region agent log
fn agent_log(hypothesis_id: &str, location: &str, message: &str, data: serde_json::Value) {
    // NOTE: do not log secrets/PII
    let payload = serde_json::json!({
        "sessionId": "debug-session",
        "runId": "run1",
        "hypothesisId": hypothesis_id,
        "location": location,
        "message": message,
        "data": data,
        "timestamp": Utc::now().timestamp_millis(),
    });

    let _ = std::fs::create_dir_all("/Users/horizon/Desktop/work/arda-ingest/.cursor");
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .append(true)
        .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
    {
        let _ = writeln!(f, "{}", payload);
    }
}

fn value_kind(v: Option<&Value>) -> &'static str {
    match v {
        None => "missing",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "bool",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

fn extract_stringish(v: Option<&Value>) -> Option<String> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.is_empty() {
                None
            } else {
                Some(s.to_string())
            }
        }
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Object(m)) => {
            // Common shapes from extractors: { name }, { value }, { company_name }, { text }
            extract_stringish(m.get("name"))
                .or_else(|| extract_stringish(m.get("company_name")))
                .or_else(|| extract_stringish(m.get("text")))
                .or_else(|| extract_stringish(m.get("value")))
                .or_else(|| extract_stringish(m.get("amount")))
        }
        Some(Value::Array(arr)) => arr.iter().find_map(|x| extract_stringish(Some(x))),
        Some(Value::Bool(b)) => Some(b.to_string()),
    }
}

fn deal_from_extraction_json(
    extraction: &Value,
) -> crate::models::deal_extraction::DealExtractionResult {
    let mut deal = crate::models::deal_extraction::DealExtractionResult::default();

    let borrower_v = extraction.get("borrower");
    let lender_v = extraction.get("lender");
    let originator_v = extraction.get("originator");
    let investor_v = extraction.get("investor");
    let facility_amount_v = extraction.get("facility_amount");
    let principal_amount_v = extraction.get("principal_amount");
    let interest_rate_v = extraction.get("interest_rate");

    deal.borrower_name = extract_stringish(borrower_v);
    // "lender" commonly means the originator/agent in our internal model
    deal.originator_name = extract_stringish(lender_v).or_else(|| extract_stringish(originator_v));
    // Keep existing heuristic: investor may appear as "investor" or sometimes reuses lender
    deal.investor_name = extract_stringish(investor_v).or_else(|| extract_stringish(lender_v));
    deal.principal_amount =
        extract_stringish(facility_amount_v).or_else(|| extract_stringish(principal_amount_v));
    deal.interest_rate = extract_stringish(interest_rate_v);

    deal
}
// #endregion agent log

/// Get extracted deal information for user preview and confirmation
///
/// Returns the extracted deal-level information from a document for the user to review.
/// The document must have deal extraction results stored in the database.
///
/// # Workflow
/// 1. Document is uploaded and processed
/// 2. Deal extraction is performed (parallel to taxonomy extraction)
/// 3. User calls this endpoint to preview extracted deal info
/// 4. User confirms via /confirm-deal endpoint
#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/deal-preview",
    params(
        ("id" = Uuid, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Deal extraction preview retrieved", body = DealPreviewResponse),
        (status = 404, description = "Document not found or no deal extraction available"),
        (status = 500, description = "Internal server error")
    ),
    tag = "deals"
)]
pub async fn get_deal_preview(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<DealPreviewResponse>, AppError> {
    info!("Fetching deal preview for document: {}", id);
    agent_log(
        "A",
        "src/routes/deal.rs:get_deal_preview",
        "deal-preview request",
        serde_json::json!({ "document_id": id.to_string() }),
    );

    // Always load the document record first so this endpoint can be used as a true preview
    // even before deal_extraction is present.
    let document = state.document_db.get_document(&id).await?;
    let record = match document {
        Some(r) => r,
        None => {
            agent_log(
                "A",
                "src/routes/deal.rs:get_deal_preview",
                "document not found",
                serde_json::json!({ "document_id": id.to_string() }),
            );
            return Err(AppError::NotFound(format!("Document not found: {}", id)));
        }
    };

    // Get deal extraction from database (optional)
    let deal_extraction = state.orchestrator.get_deal_extraction(&id).await?;

    // Build deal data - prefer deal_extraction, but ALWAYS attach raw_extraction when present
    // and fill missing core fields from extraction_results (so the preview is comprehensive).
    let mut preview_source: Option<String> = None;
    let mut raw_extraction: Option<Value> = None;

    // Pull the first NuExtract extraction JSON if present (used for raw preview + field fill).
    let extraction_json_opt: Option<Value> = record
        .extraction_results
        .as_ref()
        .and_then(|results| results.first())
        .map(|r| r.extraction.clone());
    if let Some(extraction_json) = extraction_json_opt.clone() {
        raw_extraction = Some(extraction_json);
    }

    let mut deal_data = if let Some(extraction) = &deal_extraction {
        debug!("Found deal extraction for document: {}", id);
        preview_source = Some("deal_extraction".to_string());
        extraction.deal.clone()
    } else {
        debug!("No deal extraction found, falling back to extraction_results");
        // Fallback: Extract from extraction_results (same logic as frontend)
        let mut fallback_deal = crate::models::deal_extraction::DealExtractionResult::default();

        if let Some(extraction_results) = &record.extraction_results {
            agent_log(
                "B",
                "src/routes/deal.rs:get_deal_preview",
                "extraction_results present",
                serde_json::json!({ "count": extraction_results.len() }),
            );

            if let Some(first_result) = extraction_results.first() {
                let extraction = &first_result.extraction;
                raw_extraction = Some(extraction.clone());
                preview_source = Some("extraction_results".to_string());

                // Hypothesis logging: key presence/types
                let borrower_v = extraction.get("borrower");
                let lender_v = extraction.get("lender");
                let originator_v = extraction.get("originator");
                let investor_v = extraction.get("investor");
                let facility_amount_v = extraction.get("facility_amount");
                let interest_rate_v = extraction.get("interest_rate");

                let keys: Vec<String> = extraction
                    .as_object()
                    .map(|m| m.keys().take(30).cloned().collect())
                    .unwrap_or_default();

                agent_log(
                    "C",
                    "src/routes/deal.rs:get_deal_preview",
                    "extraction json shape",
                    serde_json::json!({
                        "top_level_keys_sample": keys,
                        "borrower_kind": value_kind(borrower_v),
                        "lender_kind": value_kind(lender_v),
                        "originator_kind": value_kind(originator_v),
                        "investor_kind": value_kind(investor_v),
                        "facility_amount_kind": value_kind(facility_amount_v),
                        "interest_rate_kind": value_kind(interest_rate_v),
                    }),
                );

                // Map extraction fields to deal fields (more robust than simple as_str)
                fallback_deal = deal_from_extraction_json(extraction);

                // Keep the existing "kind" instrumentation coverage
                let _ = (
                    borrower_v,
                    lender_v,
                    originator_v,
                    investor_v,
                    facility_amount_v,
                    interest_rate_v,
                );
            }
        } else {
            agent_log(
                "B",
                "src/routes/deal.rs:get_deal_preview",
                "extraction_results missing on document",
                serde_json::json!({}),
            );
        }

        fallback_deal
    };

    // If we have both sources, fill missing deal fields from extraction JSON.
    if let Some(extraction_json) = extraction_json_opt.as_ref() {
        let before = serde_json::json!({
            "borrower": deal_data.borrower_name.is_some(),
            "originator": deal_data.originator_name.is_some(),
            "principal_amount": deal_data.principal_amount.is_some(),
        });
        let fallback = deal_from_extraction_json(extraction_json);
        deal_data.merge_with(&fallback);
        let after = serde_json::json!({
            "borrower": deal_data.borrower_name.is_some(),
            "originator": deal_data.originator_name.is_some(),
            "principal_amount": deal_data.principal_amount.is_some(),
        });

        // Mark preview source if we actually needed the fallback for core fields.
        if before != after {
            preview_source = Some(match preview_source.as_deref() {
                Some("deal_extraction") => "deal_extraction+extraction_results".to_string(),
                Some(other) => format!("{other}+extraction_results"),
                None => "extraction_results".to_string(),
            });
        }

        agent_log(
            "E",
            "src/routes/deal.rs:get_deal_preview",
            "deal_extraction merged with extraction_results (core field presence)",
            serde_json::json!({ "before": before, "after": after, "preview_source": preview_source }),
        );
    }

    // Check if we have actual data (not just empty/default values)
    let has_actual_data = deal_data.borrower_name.is_some()
        || deal_data.originator_name.is_some()
        || deal_data.principal_amount.is_some();

    agent_log(
        "D",
        "src/routes/deal.rs:get_deal_preview",
        "deal-preview computed fields presence",
        serde_json::json!({
            "preview_source": preview_source,
            "has_actual_data": has_actual_data,
            "has_borrower": deal_data.borrower_name.is_some(),
            "has_originator": deal_data.originator_name.is_some(),
            "has_principal_amount": deal_data.principal_amount.is_some(),
        }),
    );

    // Check if extraction requires human review based on confidence levels
    let requires_review = !has_actual_data || deal_data.requires_human_review();

    if requires_review {
        info!(
            "Deal extraction for document {} requires human review (low confidence or ambiguous)",
            id
        );
    }

    // Prepare notes from extraction warnings if any
    let notes = if !deal_data.extraction_warnings.is_empty() || !has_actual_data {
        let mut n = deal_data.extraction_warnings.clone();
        if !has_actual_data {
            n.push("Preview available, but core deal fields are not yet present. Check raw_extraction for full extracted JSON.".to_string());
        }
        Some(n)
    } else {
        None
    };

    // Get document type from extraction metadata if available
    let document_type = record
        .extraction_results
        .as_ref()
        .and_then(|results| results.first())
        .and_then(|r| {
            r.extraction
                .get("document_type")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });

    // Use current timestamp if no extraction timestamp available
    let extracted_at = deal_extraction
        .as_ref()
        .map(|e| e.extracted_at)
        .unwrap_or_else(chrono::Utc::now);

    // Build a "status-like" preview object but omit OCR text (by construction).
    let fresh_s3_url = state
        .s3_service
        .get_presigned_url(&record.s3_key, 7 * 24 * 3600)
        .await
        .unwrap_or_else(|_| record.s3_url.clone());

    let progress = record.progress.and_then(|p| {
        serde_json::from_value::<crate::models::progress::ProcessingProgress>(p).ok()
    });
    let progress_percentage = progress
        .as_ref()
        .map(|p| p.progress_percentage)
        .unwrap_or(0);

    let deal_extraction_error = record.deal_extraction.as_ref().and_then(|de| {
        de.get("extraction_error")
            .and_then(|e| e.as_str())
            .map(|s| s.to_string())
    });

    let total_processing_time_seconds =
        (record.updated_at - record.created_at).num_milliseconds() as f64 / 1000.0;

    let document_preview = DealPreviewDocumentPreview {
        id: record.id.clone(),
        status: record.status.clone(),
        progress_percentage,
        s3_key: record.s3_key.clone(),
        s3_url: fresh_s3_url,
        filename: record.filename.clone(),
        error_message: record.error_message.clone(),
        retry_count: record.retry_count,
        created_at: record.created_at,
        updated_at: record.updated_at,
        ocr_metadata: record.ocr_metadata.clone(),
        deal_tape_data: record.deal_tape_data.clone(),
        progress,
        deal_extraction: record.deal_extraction.clone(),
        deal_extraction_error,
        total_processing_time_seconds: Some(total_processing_time_seconds),
        extraction_results: record.extraction_results.clone(),
    };

    agent_log(
        "F",
        "src/routes/deal.rs:get_deal_preview",
        "built document preview (status-like) without ocr_text",
        serde_json::json!({
            "extraction_results_count": document_preview.extraction_results.as_ref().map(|v| v.len()).unwrap_or(0),
            "has_deal_extraction_json": document_preview.deal_extraction.is_some(),
            "has_ocr_metadata": document_preview.ocr_metadata.is_some()
        }),
    );

    // Pull related records for preview UX (covenants + collaterals)
    let covenant_query = CovenantQuery {
        document_id: Some(id.to_string()),
        covenant_type: None,
        subtype: None,
        test_frequency: None,
        search: None,
        limit: 1000,
        offset: 0,
    };
    let (covenants, covenants_total, covenants_err): (Vec<Value>, usize, Option<String>) =
        match state
            .document_db
            .query_covenants_from_table(&covenant_query)
            .await
        {
            Ok((v, t)) => (v, t, None),
            Err(e) => {
                agent_log(
                    "G1",
                    "src/routes/deal.rs:get_deal_preview",
                    "failed to query covenants for preview",
                    serde_json::json!({ "document_id": id.to_string(), "error": e.to_string() }),
                );
                (Vec::new(), 0, Some(e.to_string()))
            }
        };
    let covenants_count = covenants.len();

    let collateral_query = CollateralQuery {
        document_id: Some(id.to_string()),
        grantor_name: None,
        secured_party_name: None,
        has_pledged_securities: None,
        has_article_9: None,
        has_real_property: None,
        search: None,
        limit: 1000,
        offset: 0,
    };
    let (collaterals, collaterals_total, collaterals_err): (Vec<Value>, usize, Option<String>) =
        match state
            .document_db
            .query_collaterals_from_table(&collateral_query)
            .await
        {
            Ok((v, t)) => (v, t, None),
            Err(e) => {
                agent_log(
                    "G2",
                    "src/routes/deal.rs:get_deal_preview",
                    "failed to query collaterals for preview",
                    serde_json::json!({ "document_id": id.to_string(), "error": e.to_string() }),
                );
                (Vec::new(), 0, Some(e.to_string()))
            }
        };
    let collaterals_count = collaterals.len();

    let collateral_item_query = CollateralItemQuery {
        document_id: Some(id.to_string()),
        grantor_name: None,
        secured_party_name: None,
        r#type: None,
        search: None,
        limit: 2000,
        offset: 0,
    };
    let (collateral_items, collateral_items_total, collateral_items_err) = match state
        .document_db
        .query_collateral_items_from_table(&collateral_item_query)
        .await
    {
        Ok((v, t)) => (v, t, None),
        Err(e) => {
            agent_log(
                "G3",
                "src/routes/deal.rs:get_deal_preview",
                "failed to query collateral_items for preview",
                serde_json::json!({ "document_id": id.to_string(), "error": e.to_string() }),
            );
            (Vec::new(), 0, Some(e.to_string()))
        }
    };
    let collateral_items_count = collateral_items.len();

    agent_log(
        "G",
        "src/routes/deal.rs:get_deal_preview",
        "related records queried for preview",
        serde_json::json!({
            "document_id": id.to_string(),
            "covenants_count": covenants_count,
            "covenants_total": covenants_total,
            "collaterals_count": collaterals_count,
            "collaterals_total": collaterals_total,
            "collateral_items_count": collateral_items_count,
            "collateral_items_total": collateral_items_total,
            "covenants_err": covenants_err,
            "collaterals_err": collaterals_err,
            "collateral_items_err": collateral_items_err
        }),
    );

    Ok(Json(DealPreviewResponse {
        document_id: id,
        deal: deal_data,
        document: document_preview,
        covenants: Some(crate::models::covenant::CovenantQueryResponse {
            covenants,
            total: covenants_total,
            count: covenants_count,
            limit: covenant_query.limit,
            offset: covenant_query.offset,
        }),
        collaterals: Some(crate::models::collateral::CollateralQueryResponse {
            collaterals,
            total: collaterals_total,
            count: collaterals_count,
            limit: collateral_query.limit,
            offset: collateral_query.offset,
        }),
        collateral_items: Some(
            crate::models::collateral_item::CollateralItemQueryResponse {
                items: collateral_items,
                total: collateral_items_total,
                count: collateral_items_count,
                limit: collateral_item_query.limit,
                offset: collateral_item_query.offset,
            },
        ),
        preview_source,
        raw_extraction,
        document_type,
        extracted_at,
        requires_human_review: requires_review,
        notes,
    }))
}

/// Confirm extracted deal information
///
/// After reviewing the extracted deal information, the user can confirm that
/// the deal has been handled (typically created directly in the ARDA Credit Server
/// by the frontend). This endpoint will:
/// 1. Clear the deal extraction data from the ingestion database
/// 2. Mark the document as complete
///
/// Note: This endpoint does NOT create deals in the ARDA Credit Server.
/// The frontend handles deal creation directly.
#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/confirm-deal",
    params(
        ("id" = Uuid, Path, description = "Document UUID")
    ),
    request_body = ConfirmDealRequest,
    responses(
        (status = 200, description = "Deal confirmed and document marked complete", body = ConfirmDealResponse),
        (status = 400, description = "Validation error - document not in correct status"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "deals"
)]
pub async fn confirm_deal(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    // Accept request body for backward compatibility but don't require it
    Json(_request): Json<ConfirmDealRequest>,
) -> Result<Json<ConfirmDealResponse>, AppError> {
    info!("Confirming deal for document: {}", id);

    // Call simplified orchestrator method
    state.orchestrator.confirm_deal(&id).await?;

    info!("Successfully confirmed deal for document {}", id);

    // Return simplified response (no loan_tape_id since we're not creating it)
    Ok(Json(ConfirmDealResponse {
        success: true,
        loan_tape_id: None,
        borrower_id: None,
        originator_id: None,
        investor_id: None,
        errors: None,
        warnings: None,
    }))
}
