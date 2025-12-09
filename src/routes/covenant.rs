use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use std::sync::Arc;
use tracing::info;

use crate::{
    error::AppError,
    models::covenant_query::{CovenantQuery, CovenantQueryResponse},
    state::AppState,
};

/// List all covenants with filtering and pagination
///
/// This endpoint queries covenants across all Credit Agreement documents
/// with support for filtering by type, subtype, frequency, and full-text search.
#[utoipa::path(
    get,
    path = "/api/v1/covenants",
    params(
        CovenantQuery
    ),
    responses(
        (status = 200, description = "Covenants retrieved successfully", body = CovenantQueryResponse),
        (status = 400, description = "Invalid query parameters"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "covenants"
)]
pub async fn list_covenants(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CovenantQuery>,
) -> Result<(StatusCode, Json<CovenantQueryResponse>), AppError> {
    info!("Listing covenants with filters: {:?}", query);

    // Query covenants with all filters from dedicated covenants table
    let (covenants, total) = state.document_db.query_covenants_from_table(&query).await?;

    let count = covenants.len();

    info!(
        "Retrieved {} covenants (total: {}) with filters",
        count, total
    );

    Ok((
        StatusCode::OK,
        Json(CovenantQueryResponse {
            covenants,
            total,
            count,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// List covenants for a specific document
///
/// This endpoint queries covenants for a specific Credit Agreement document
/// with support for filtering by type, subtype, frequency, and full-text search.
#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/covenants",
    params(
        ("id" = String, Path, description = "Document ID"),
        CovenantQuery
    ),
    responses(
        (status = 200, description = "Document covenants retrieved successfully", body = CovenantQueryResponse),
        (status = 400, description = "Invalid query parameters"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "covenants"
)]
pub async fn list_document_covenants(
    State(state): State<Arc<AppState>>,
    Path(document_id): Path<String>,
    Query(mut query): Query<CovenantQuery>,
) -> Result<(StatusCode, Json<CovenantQueryResponse>), AppError> {
    info!(
        "Listing covenants for document {} with filters: {:?}",
        document_id, query
    );

    // Override document_id from path parameter
    query.document_id = Some(document_id.clone());

    // Query covenants with all filters from dedicated covenants table
    let (covenants, total) = state.document_db.query_covenants_from_table(&query).await?;

    let count = covenants.len();

    info!(
        "Retrieved {} covenants (total: {}) for document {}",
        count, total, document_id
    );

    Ok((
        StatusCode::OK,
        Json(CovenantQueryResponse {
            covenants,
            total,
            count,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// Re-process and store covenants for an existing document
///
/// This endpoint is useful for testing - it re-runs covenant storage
/// on a document's existing extraction results without re-uploading.
#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/reprocess-covenants",
    params(
        ("id" = String, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Covenants reprocessed successfully"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "covenants"
)]
pub async fn reprocess_covenants(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    info!("Re-processing covenants for document {}", id);

    // Parse document ID
    let document_id = uuid::Uuid::parse_str(&id)
        .map_err(|_| AppError::ValidationError("Invalid document ID format".to_string()))?;

    // Get the document to access extraction results
    let document = state
        .document_db
        .get_document(&document_id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Document {} not found", id)))?;

    // Check if document has extraction results
    let extraction_results = document
        .extraction_results
        .as_ref()
        .ok_or_else(|| AppError::ValidationError(
            "Document has no extraction results to process".to_string(),
        ))?;

    if extraction_results.is_empty() {
        return Err(AppError::ValidationError(
            "Document has no extraction results to process".to_string(),
        ));
    }

    // Re-run covenant storage
    let count = state
        .document_db
        .store_covenants(&document_id, &document.user_id, extraction_results)
        .await?;

    info!(
        "Successfully re-processed and stored {} covenants for document {}",
        count, id
    );

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Covenants reprocessed successfully",
            "document_id": id,
            "covenants_stored": count
        })),
    ))
}


/// Re-extract document from existing OCR text
///
/// This endpoint is useful for testing - it re-runs the extraction pipeline
/// on a document's existing OCR text using the updated extraction schema.
#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/reextract",
    params(
        ("id" = String, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Document re-extracted successfully"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "covenants"
)]
pub async fn reextract_document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    info!("Re-extracting document {} from OCR text", id);

    // Parse document ID
    let document_id = uuid::Uuid::parse_str(&id)
        .map_err(|_| AppError::ValidationError("Invalid document ID format".to_string()))?;

    // Call orchestrator method to handle re-extraction
    let covenant_count = state
        .orchestrator
        .reextract_from_ocr(&document_id)
        .await?;

    info!(
        "Successfully re-extracted document {} - stored {} covenants",
        id, covenant_count
    );

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Document re-extracted successfully",
            "document_id": id,
            "covenants_stored": covenant_count
        })),
    ))
}
