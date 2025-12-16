use axum::{
    extract::{Multipart, Query, State},
    http::StatusCode,
    response::{IntoResponse, Json},
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::HashMap, sync::Arc};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::field_mapping::*,
    services::loan_tape_processing::DealTapeParser,
    state::AppState,
};

/// Preview field mappings for an uploaded CSV
///
/// Analyzes the CSV headers and sample data, returns AI-suggested mappings
/// for user review and confirmation.
///
/// Request: multipart/form-data with "file" field containing CSV
#[utoipa::path(
    post,
    path = "/api/v1/documents/field-mappings/preview",
    responses(
        (status = 200, description = "Field mapping suggestions generated"),
        (status = 400, description = "Invalid CSV file"),
        (status = 500, description = "Internal server error")
    ),
    tag = "field-mappings"
)]
pub async fn preview_field_mappings(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, AppError> {
    info!("Received field mapping preview request");

    // Extract CSV file from multipart form data
    let mut file_data: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        error!("Failed to read multipart field: {}", e);
        AppError::ValidationError(format!("Invalid multipart data: {}", e))
    })? {
        let field_name = field.name().unwrap_or("unknown").to_string();

        match field_name.as_str() {
            "file" => {
                filename = field.file_name().map(|s| s.to_string());
                file_data = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| {
                            error!("Failed to read file data: {}", e);
                            AppError::ValidationError(format!("Failed to read file: {}", e))
                        })?
                        .to_vec(),
                );
            }
            _ => {
                info!("Ignoring unknown multipart field: {}", field_name);
            }
        }
    }

    let file_data = file_data.ok_or_else(|| {
        AppError::ValidationError("No file provided in multipart form".to_string())
    })?;

    let filename = filename.unwrap_or_else(|| "unknown.csv".to_string());

    info!("Processing file: {} ({} bytes)", filename, file_data.len());

    // Parse the CSV
    let parsed_csv = DealTapeParser::parse(&file_data, &filename)?;

    if parsed_csv.sheets.is_empty() {
        return Err(AppError::ValidationError("CSV file is empty".to_string()));
    }

    // Get the first sheet
    let sheet = &parsed_csv.sheets[0];
    let headers = &sheet.headers;
    let rows = &sheet.rows;

    info!("Found {} headers and {} rows", headers.len(), rows.len());

    if headers.is_empty() {
        return Err(AppError::ValidationError("CSV has no headers".to_string()));
    }

    // Take first 5 rows as samples
    let sample_rows: Vec<HashMap<String, String>> = rows.iter().take(5).cloned().collect();

    // Generate session ID for this upload
    let session_id = Uuid::new_v4().to_string();

    info!("Generated session ID: {}", session_id);

    // Check cache and generate AI suggestions for each field
    let mut cached_mappings = Vec::new();
    let mut unknown_fields = Vec::new();

    for header in headers {
        match state.field_mapper.get_cached_mapping(header).await? {
            Some(cached) => {
                info!(
                    "Found cached mapping for '{}': {}",
                    header, cached.target_field
                );
                cached_mappings.push(FieldMappingSuggestion {
                    source_field: header.to_string(),
                    target_field: cached.target_field,
                    confidence: cached.confidence_score,
                    explanation: format!(
                        "Previously approved mapping (used {} times)",
                        cached.usage_count
                    ),
                    sample_values: sample_rows
                        .iter()
                        .filter_map(|r| r.get(header).cloned())
                        .filter(|v| !v.is_empty())
                        .take(3)
                        .collect(),
                    from_cache: true,
                });
            }
            None => {
                info!("No cached mapping found for '{}'", header);
                unknown_fields.push(header.to_string());
            }
        }
    }

    // Generate AI suggestions for unknown fields
    let mut suggested_mappings = Vec::new();
    let mut uncertain_mappings = Vec::new();

    if !unknown_fields.is_empty() {
        info!(
            "Generating AI suggestions for {} unknown fields",
            unknown_fields.len()
        );

        let ai_suggestions = state
            .field_mapper
            .generate_suggestions(&unknown_fields, &sample_rows)
            .await?;

        for suggestion in ai_suggestions {
            if suggestion.confidence >= 0.7 {
                suggested_mappings.push(suggestion);
            } else {
                uncertain_mappings.push(suggestion);
            }
        }
    }

    // Store the session data (CSV + metadata) temporarily
    // For now, we'll just generate the response
    // In a production system, you'd store this in Redis or a temporary table

    info!(
        "Field mapping preview complete: {} cached, {} suggested, {} uncertain",
        cached_mappings.len(),
        suggested_mappings.len(),
        uncertain_mappings.len()
    );

    let response = MappingPreviewResponse {
        session_id,
        total_columns: headers.len(),
        cached_mappings,
        suggested_mappings,
        uncertain_mappings,
        available_target_fields:
            crate::services::field_mapper::FieldMapperService::get_taxonomy_schema(),
    };

    Ok((StatusCode::OK, Json(response)))
}

/// Apply user-confirmed field mappings and proceed with ingestion
///
/// Takes the user's approved/rejected mapping decisions, saves them to cache,
/// and triggers the actual CSV ingestion with the confirmed mappings.
pub async fn apply_field_mappings(
    State(state): State<Arc<AppState>>,
    Json(confirmation): Json<MappingConfirmationRequest>,
) -> Result<impl IntoResponse, AppError> {
    info!(
        "Received mapping confirmation for session: {}",
        confirmation.session_id
    );

    // TODO: Retrieve the original CSV data from temporary storage using session_id
    // For now, this is a placeholder

    // Process each decision
    for decision in &confirmation.decisions {
        // Get sample values from the original CSV
        // For now, using empty vector as placeholder
        let sample_values = Vec::new();

        // Save the mapping (approved or rejected)
        state
            .field_mapper
            .save_mapping(decision, sample_values)
            .await?;
    }

    // Count approved mappings
    let approved_count = confirmation.decisions.iter().filter(|d| d.approved).count();
    let rejected_count = confirmation
        .decisions
        .iter()
        .filter(|d| !d.approved)
        .count();

    info!(
        "Mapping confirmation complete: {} approved, {} rejected",
        approved_count, rejected_count
    );

    // TODO: Proceed with actual CSV ingestion using the confirmed mappings
    // This would involve:
    // 1. Retrieving the CSV data from temporary storage
    // 2. Applying the confirmed mappings during transformation
    // 3. Triggering the normal ingestion pipeline

    Ok((
        StatusCode::OK,
        Json(json!({
            "message": "Field mappings applied successfully",
            "approved_count": approved_count,
            "rejected_count": rejected_count,
            "session_id": confirmation.session_id,
        })),
    ))
}

/// List all cached field mappings
///
/// Returns all field mappings stored in the cache, with optional filtering.
pub async fn list_field_mappings(
    State(state): State<Arc<AppState>>,
    Query(query): Query<FieldMappingsQuery>,
) -> Result<impl IntoResponse, AppError> {
    info!("Listing field mappings with query: {:?}", query);

    let response = state.field_mapper.list_mappings(query).await?;

    info!("Returning {} field mappings", response.total);

    Ok((StatusCode::OK, Json(response)))
}

/// Export field mappings in OpenPipe training format
///
/// Returns all approved mappings formatted for OpenPipe model fine-tuning.
/// Export field mappings for AI training
///
/// Returns approved field mappings in a format suitable for training data export.
#[utoipa::path(
    get,
    path = "/api/v1/documents/field-mappings/export",
    responses(
        (status = 200, description = "Training data exported"),
        (status = 500, description = "Internal server error")
    ),
    tag = "field-mappings"
)]
pub async fn export_training_data(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    info!("Exporting field mappings for training");

    let training_examples = state.field_mapper.export_for_training().await?;

    info!("Exported {} training examples", training_examples.len());

    Ok((StatusCode::OK, Json(training_examples)))
}

/// Confirm field mappings for a document and continue processing
///
/// After user reviews and confirms/denies field mapping suggestions from batch upload,
/// this endpoint saves the decisions and triggers the actual document processing.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct ConfirmDocumentMappingsRequest {
    /// The document ID from the batch upload response
    pub document_id: Uuid,
    /// User ID for company validation (REQUIRED for loan tape processing)
    pub user_id: String,
    /// User's mapping decisions (approved/rejected)
    pub decisions: Vec<MappingDecision>,
}

/// Confirm user's field mapping decisions and start document processing
///
/// After the user reviews AI-generated field mapping suggestions,
/// this endpoint saves the decisions and triggers the actual document processing.
/// The user_id is REQUIRED for company validation in loan tape uploads.
#[utoipa::path(
    post,
    path = "/api/v1/documents/field-mappings/confirm",
    request_body = ConfirmDocumentMappingsRequest,
    responses(
        (status = 200, description = "Field mappings confirmed and processing started"),
        (status = 400, description = "Invalid request or missing user_id"),
        (status = 500, description = "Internal server error")
    ),
    tag = "field-mappings"
)]
pub async fn confirm_document_mappings(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ConfirmDocumentMappingsRequest>,
) -> Result<impl IntoResponse, AppError> {
    info!(
        "Received mapping confirmation for document: {}",
        request.document_id
    );

    // Retrieve the document from database to get S3 key and metadata
    let mut doc_record = state
        .document_db
        .get_db_client()
        .query("SELECT * FROM type::thing('documents', $doc_id)")
        .bind(("doc_id", request.document_id.to_string()))
        .await
        .map_err(|e| {
            error!("Failed to query document from database: {}", e);
            AppError::InternalError(format!("Failed to retrieve document: {}", e))
        })?;

    let mut result: Vec<serde_json::Value> = doc_record.take(0).map_err(|e| {
        error!("Failed to deserialize document: {}", e);
        AppError::InternalError(format!("Failed to parse document: {}", e))
    })?;

    let doc = result.pop().ok_or_else(|| {
        error!("Document {} not found in database", request.document_id);
        AppError::ValidationError(format!("Document {} not found", request.document_id))
    })?;

    let s3_key = doc
        .get("s3_key")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::InternalError("Missing s3_key in document".to_string()))?
        .to_string();

    let filename = doc
        .get("filename")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::InternalError("Missing filename in document".to_string()))?
        .to_string();

    info!("Retrieving CSV from S3: {}", s3_key);

    // Download CSV from S3
    let csv_bytes = state.s3_service.download_file(&s3_key).await?;

    info!(
        "Downloaded CSV {} ({} bytes), parsing...",
        filename,
        csv_bytes.len()
    );

    // Parse CSV
    let parsed_csv =
        crate::services::loan_tape_processing::DealTapeParser::parse(&csv_bytes, &filename)?;

    if parsed_csv.sheets.is_empty() {
        return Err(AppError::ValidationError("CSV has no data".to_string()));
    }

    let sheet = &parsed_csv.sheets[0];
    let rows = &sheet.rows;

    // Process each decision and save to cache (with actual sample values from CSV)
    for decision in &request.decisions {
        // Extract sample values from the CSV for this field
        let sample_values: Vec<String> = rows
            .iter()
            .filter_map(|row| row.get(&decision.source_field).cloned())
            .filter(|v| !v.is_empty())
            .take(5)
            .collect();

        // Try to save the mapping (approved or rejected)
        // If cache save fails (permissions, etc.), log warning but continue processing
        match state
            .field_mapper
            .save_mapping(decision, sample_values)
            .await
        {
            Ok(_) => {
                info!(
                    "Saved mapping to cache: {} -> {}",
                    decision.source_field, decision.target_field
                );
            }
            Err(e) => {
                warn!(
                    "Failed to save mapping to cache (continuing anyway): {} -> {} - Error: {}",
                    decision.source_field, decision.target_field, e
                );
            }
        }
    }

    // Count approved mappings
    let approved_count = request.decisions.iter().filter(|d| d.approved).count();
    let rejected_count = request.decisions.iter().filter(|d| !d.approved).count();

    info!(
        "Mapping confirmation saved for document {}: {} approved, {} rejected",
        request.document_id, approved_count, rejected_count
    );

    // Trigger CSV processing with confirmed mappings
    info!(
        "Starting CSV processing for document {}",
        request.document_id
    );

    // Get user_id from request (now required)
    let user_id = request.user_id.clone();

    // Spawn background task to process the CSV
    let state_clone = state.clone();
    let doc_id = request.document_id;
    tokio::spawn(async move {
        info!(
            "Processing CSV document {} with confirmed field mappings for user {}",
            doc_id, user_id
        );

        // Process through orchestrator (process_deal_tape handles errors internally)
        state_clone
            .orchestrator
            .process_deal_tape(doc_id, csv_bytes, filename, user_id)
            .await;

        info!("CSV processing completed for document {}", doc_id);
    });

    Ok((
        StatusCode::OK,
        Json(json!({
            "message": "Field mappings confirmed and processing started",
            "document_id": request.document_id,
            "approved_count": approved_count,
            "rejected_count": rejected_count,
        })),
    ))
}
