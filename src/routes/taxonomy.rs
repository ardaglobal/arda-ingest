#![allow(dead_code)]

use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tracing::info;

use crate::{error::AppError, services::taxonomy_insertion::TaxonomyInsertionService};

/// Request payload for taxonomy insertion
///
/// This represents the BAML-validated JSON output from NuExtract
#[derive(Debug, Deserialize)]
pub struct TaxonomyInsertionRequest {
    /// The taxonomy document data from NuExtract
    /// Must include "document_type" and "document_id" fields
    #[serde(flatten)]
    pub data: Value,
}

/// Response after successful taxonomy insertion
#[derive(Debug, Serialize)]
pub struct TaxonomyInsertionResponse {
    pub success: bool,
    pub record_id: String,
    pub document_type: String,
    pub message: String,
}

/// Insert a single taxonomy record
///
/// This endpoint accepts BAML-validated JSON from NuExtract and inserts it
/// into the ARDA database via the appropriate taxonomy API endpoint.
///
/// # Example Request
///
/// ```json
/// {
///   "document_type": "credit_agreement",
///   "document_id": "CA-2025-001",
///   "executed_pdf_hash": "sha256:abc123...",
///   "effective_date": "2025-01-01",
///   ...
/// }
/// ```
#[utoipa::path(
    post,
    path = "/api/v1/taxonomy/insert",
    request_body = TaxonomyInsertionRequest,
    responses(
        (status = 201, description = "Taxonomy record inserted successfully", body = TaxonomyInsertionResponse),
        (status = 400, description = "Invalid request data"),
        (status = 502, description = "External API error"),
    ),
    tag = "taxonomy"
)]
pub async fn insert_taxonomy_record(
    State(service): State<TaxonomyInsertionService>,
    Json(request): Json<TaxonomyInsertionRequest>,
) -> Result<Response, AppError> {
    info!("Received taxonomy insertion request");

    // Validate the structure before processing
    service.validate_nuextract_output(&request.data)?;

    // Extract document_type for logging (before consuming request.data)
    let doc_type = request
        .data
        .get("document_type")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string(); // Convert to String to avoid borrow issues

    info!("Processing {} document", doc_type);

    // Process the NuExtract output and insert into database
    let result = service.process_nuextract_output(request.data).await?;

    info!("Successfully inserted taxonomy record: {}", result.id);

    let response = TaxonomyInsertionResponse {
        success: true,
        record_id: result.id.clone(),
        document_type: doc_type.clone(),
        message: format!("Successfully inserted {} record", doc_type),
    };

    Ok((StatusCode::CREATED, Json(response)).into_response())
}

/// Batch insert multiple taxonomy records
///
/// This endpoint accepts an array of BAML-validated JSON objects from NuExtract
/// and inserts them into the ARDA database.
#[derive(Debug, Deserialize)]
pub struct BatchInsertionRequest {
    pub records: Vec<Value>,
}

#[derive(Debug, Serialize)]
pub struct BatchInsertionResponse {
    pub total: usize,
    pub successful: usize,
    pub failed: usize,
    pub record_ids: Vec<String>,
    pub errors: Vec<BatchInsertionError>,
}

#[derive(Debug, Serialize)]
pub struct BatchInsertionError {
    pub index: usize,
    pub error: String,
}

#[utoipa::path(
    post,
    path = "/api/v1/taxonomy/batch-insert",
    request_body = BatchInsertionRequest,
    responses(
        (status = 200, description = "Batch processing completed", body = BatchInsertionResponse),
        (status = 400, description = "Invalid request data"),
    ),
    tag = "taxonomy"
)]
pub async fn batch_insert_taxonomy_records(
    State(service): State<TaxonomyInsertionService>,
    Json(request): Json<BatchInsertionRequest>,
) -> Result<Json<BatchInsertionResponse>, AppError> {
    info!(
        "Received batch taxonomy insertion request with {} records",
        request.records.len()
    );

    let result = service.process_nuextract_batch(request.records).await?;

    let response = BatchInsertionResponse {
        total: result.total,
        successful: result.successful,
        failed: result.failed,
        record_ids: result.responses.iter().map(|r| r.id.clone()).collect(),
        errors: result
            .errors
            .into_iter()
            .map(|e| BatchInsertionError {
                index: e.index,
                error: e.error,
            })
            .collect(),
    };

    info!(
        "Batch processing completed: {} successful, {} failed",
        response.successful, response.failed
    );

    Ok(Json(response))
}

// Example usage in main.rs or a pipeline handler:
//
// ```rust
// // After NuExtract processing and BAML validation...
// let arda_client = ArdaApiClient::new(config.arda_api);
// let surrealdb_service = SurrealDbTaxonomyService::new(config.surrealdb).await?;
// let taxonomy_service = TaxonomyInsertionService::new(arda_client, surrealdb_service);
//
// let nuextract_output = nuextract_model.extract(sections).await?;
// let validated_output = baml_validator.validate(nuextract_output)?;
//
// // This will insert into both ARDA database (via API) and SurrealDB
// let result = taxonomy_service
//     .process_nuextract_output(validated_output)
//     .await?;
//
// info!("Inserted taxonomy record: {}", result.id);
// ```
