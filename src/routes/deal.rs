#![allow(dead_code)]

use axum::{
    extract::{Path, State},
    Json,
};
use std::sync::Arc;
use tracing::{debug, error, info};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::deal_extraction::{
        ConfirmDealRequest, ConfirmDealResponse, DealPreviewResponse,
    },
    state::AppState,
};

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

    // Get deal extraction from database
    let deal_extraction = state.orchestrator.get_deal_extraction(&id).await?;

    if let Some(extraction) = deal_extraction {
        debug!("Found deal extraction for document: {}", id);

        // Check if extraction requires human review based on confidence levels
        let requires_review = extraction.deal.requires_human_review();

        if requires_review {
            info!("Deal extraction for document {} requires human review (low confidence or ambiguous)", id);
        }

        // Prepare notes from extraction warnings if any
        let notes = if !extraction.deal.extraction_warnings.is_empty() {
            Some(extraction.deal.extraction_warnings.clone())
        } else {
            None
        };

        Ok(Json(DealPreviewResponse {
            document_id: id,
            deal: extraction.deal,
            document_type: None, // TODO: Get from document metadata
            extracted_at: extraction.extracted_at,
            requires_human_review: requires_review,
            notes,
        }))
    } else {
        error!("No deal extraction found for document: {}", id);
        Err(AppError::NotFound(format!(
            "No deal extraction found for document: {}",
            id
        )))
    }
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

/// Get document extraction results (taxonomy extraction)
///
/// Returns the full extraction results including document taxonomy (covenants, terms, parties, etc.).
/// This is separate from deal-level extraction.
#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/extraction",
    params(
        ("id" = Uuid, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Extraction results retrieved"),
        (status = 404, description = "Document not found or no extraction available"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn get_extraction(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    info!("Fetching extraction results for document: {}", id);

    // Get extraction from database
    let extraction = state
        .document_db
        .get_extraction(&id)
        .await
        .map_err(|e| {
            error!("Failed to get extraction for document {}: {}", id, e);
            AppError::InternalError(format!("Failed to get extraction: {}", e))
        })?;

    if let Some(extraction_data) = extraction {
        debug!("Found extraction for document: {}", id);
        Ok(Json(extraction_data))
    } else {
        error!("No extraction found for document: {}", id);
        Err(AppError::NotFound(format!(
            "No extraction found for document: {}",
            id
        )))
    }
}
