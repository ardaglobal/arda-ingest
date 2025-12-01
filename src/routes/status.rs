use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use std::sync::Arc;
use tracing::{debug, error};
use uuid::Uuid;

use crate::{error::AppError, models::pipeline::DocumentStatusResponse, state::AppState};

/// Get document processing status
///
/// Returns the current status of a document in the ingestion pipeline,
/// including OCR progress and any error messages.
#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/status",
    params(
        ("id" = Uuid, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Document status retrieved", body = DocumentStatusResponse),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn get_document_status(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<DocumentStatusResponse>, AppError> {
    debug!("Retrieving status for document: {}", id);

    // Get document record from database
    let record = state.document_db.get_document(&id).await?.ok_or_else(|| {
        error!("Document not found: {}", id);
        AppError::InvalidFile(format!("Document not found: {}", id))
    })?;

    // Regenerate presigned URL with 7-day expiry for fresh access
    let fresh_s3_url = state
        .s3_service
        .get_presigned_url(&record.s3_key, 7 * 24 * 3600)
        .await
        .unwrap_or_else(|e| {
            error!("Failed to generate presigned URL: {}", e);
            record.s3_url.clone()
        });

    // Parse progress from JSON if available
    let progress = record.progress.and_then(|p| {
        serde_json::from_value::<crate::models::progress::ProcessingProgress>(p).ok()
    });

    // Extract progress percentage (default to 0 if not available)
    let progress_percentage = progress
        .as_ref()
        .map(|p| p.progress_percentage)
        .unwrap_or(0);

    // Extract deal extraction error if present
    let deal_extraction_error = record.deal_extraction.as_ref().and_then(|de| {
        de.get("extraction_error")
            .and_then(|e| e.as_str())
            .map(|s| s.to_string())
    });

    // Calculate total processing time from upload to current state
    let total_processing_time_seconds =
        (record.updated_at - record.created_at).num_milliseconds() as f64 / 1000.0;

    // Convert to response
    let response = DocumentStatusResponse {
        id: record.id,
        status: record.status,
        progress_percentage,
        s3_key: record.s3_key,
        s3_url: fresh_s3_url, // Use freshly generated presigned URL
        filename: record.filename,
        error_message: record.error_message,
        retry_count: record.retry_count,
        created_at: record.created_at,
        updated_at: record.updated_at,
        ocr_text: record.ocr_text,
        ocr_metadata: record.ocr_metadata,
        deal_tape_data: record.deal_tape_data,
        progress,
        deal_extraction: record.deal_extraction,
        deal_extraction_error,
        total_processing_time_seconds: Some(total_processing_time_seconds),
    };

    Ok(Json(response))
}

/// List all documents by status
///
/// Returns all documents with a specific pipeline status.
/// Useful for finding failed or in-progress documents.
#[utoipa::path(
    get,
    path = "/api/v1/documents/by-status/{status}",
    params(
        ("status" = String, Path, description = "Pipeline status (e.g., 'ocr_processing', 'ocr_failed')")
    ),
    responses(
        (status = 200, description = "Documents retrieved", body = Vec<DocumentStatusResponse>),
        (status = 400, description = "Invalid status"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn list_documents_by_status(
    State(state): State<Arc<AppState>>,
    Path(status_str): Path<String>,
) -> Result<Json<Vec<DocumentStatusResponse>>, AppError> {
    debug!("Listing documents with status: {}", status_str);

    // Parse status string
    let status = serde_json::from_value(serde_json::json!(status_str)).map_err(|e| {
        error!("Invalid status string: {}", e);
        AppError::ValidationError(format!("Invalid status: {}", status_str))
    })?;

    // Query documents
    let records = state.document_db.get_documents_by_status(status).await?;

    // Convert to responses with fresh presigned URLs
    let mut responses = Vec::new();
    for record in records {
        // Regenerate presigned URL for fresh access
        let fresh_s3_url = state
            .s3_service
            .get_presigned_url(&record.s3_key, 7 * 24 * 3600)
            .await
            .unwrap_or_else(|e| {
                error!("Failed to generate presigned URL: {}", e);
                record.s3_url.clone()
            });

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

        responses.push(DocumentStatusResponse {
            id: record.id,
            status: record.status,
            progress_percentage,
            s3_key: record.s3_key,
            s3_url: fresh_s3_url, // Use freshly generated presigned URL
            filename: record.filename,
            error_message: record.error_message,
            retry_count: record.retry_count,
            created_at: record.created_at,
            updated_at: record.updated_at,
            ocr_text: record.ocr_text,
            ocr_metadata: record.ocr_metadata,
            deal_tape_data: record.deal_tape_data,
            progress,
            deal_extraction: record.deal_extraction,
            deal_extraction_error,
            total_processing_time_seconds: Some(total_processing_time_seconds),
        });
    }

    Ok(Json(responses))
}

/// Query parameters for batch document status
#[derive(Debug, Deserialize)]
pub struct BatchStatusQuery {
    /// Comma-separated list of document IDs
    ids: String,
}

/// Get status for multiple documents by IDs
///
/// Returns the status of multiple documents in a single request.
/// Useful for batch upload tracking.
#[utoipa::path(
    get,
    path = "/api/v1/documents/batch/status",
    params(
        ("ids" = String, Query, description = "Comma-separated document UUIDs")
    ),
    responses(
        (status = 200, description = "Batch status retrieved", body = Vec<DocumentStatusResponse>),
        (status = 400, description = "Invalid document IDs"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn get_batch_document_status(
    State(state): State<Arc<AppState>>,
    Query(query): Query<BatchStatusQuery>,
) -> Result<Json<Vec<DocumentStatusResponse>>, AppError> {
    debug!("Retrieving batch status for documents: {}", query.ids);

    // Parse comma-separated UUIDs
    let ids: Vec<Uuid> = query
        .ids
        .split(',')
        .filter_map(|id_str| id_str.trim().parse::<Uuid>().ok())
        .collect();

    if ids.is_empty() {
        return Err(AppError::ValidationError(
            "No valid document IDs provided".to_string(),
        ));
    }

    debug!("Parsed {} document IDs", ids.len());

    // Fetch each document's status
    let mut responses = Vec::new();
    for id in ids {
        if let Ok(Some(record)) = state.document_db.get_document(&id).await {
            // Regenerate presigned URL for fresh access
            let fresh_s3_url = state
                .s3_service
                .get_presigned_url(&record.s3_key, 7 * 24 * 3600)
                .await
                .unwrap_or_else(|e| {
                    error!("Failed to generate presigned URL: {}", e);
                    record.s3_url.clone()
                });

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

            responses.push(DocumentStatusResponse {
                id: record.id,
                status: record.status,
                progress_percentage,
                s3_key: record.s3_key,
                s3_url: fresh_s3_url, // Use freshly generated presigned URL
                filename: record.filename,
                error_message: record.error_message,
                retry_count: record.retry_count,
                created_at: record.created_at,
                updated_at: record.updated_at,
                ocr_text: record.ocr_text,
                ocr_metadata: record.ocr_metadata,
                deal_tape_data: record.deal_tape_data,
                progress,
                deal_extraction: record.deal_extraction,
                deal_extraction_error,
                total_processing_time_seconds: Some(total_processing_time_seconds),
            });
        }
    }

    Ok(Json(responses))
}

/// Query parameters for listing documents
#[derive(Debug, Deserialize)]
pub struct ListDocumentsQuery {
    /// Filter by user ID
    pub user_id: Option<String>,
    /// Filter by user email
    pub user_email: Option<String>,
    /// Filter by pipeline status
    pub status: Option<String>,
    /// Maximum number of documents to return (default: 50)
    #[serde(default = "default_limit")]
    pub limit: usize,
    /// Number of documents to skip for pagination (default: 0)
    #[serde(default)]
    pub offset: usize,
}

fn default_limit() -> usize {
    50
}

/// List documents with optional filters
///
/// Returns documents filtered by user_id, user_email, and/or status.
/// Supports pagination via limit and offset parameters.
#[utoipa::path(
    get,
    path = "/api/v1/documents",
    params(
        ("user_id" = Option<String>, Query, description = "Filter by user ID"),
        ("user_email" = Option<String>, Query, description = "Filter by user email"),
        ("status" = Option<String>, Query, description = "Filter by pipeline status"),
        ("limit" = Option<usize>, Query, description = "Maximum number of results (default: 50)"),
        ("offset" = Option<usize>, Query, description = "Number of results to skip (default: 0)")
    ),
    responses(
        (status = 200, description = "Documents retrieved", body = Vec<DocumentStatusResponse>),
        (status = 400, description = "Invalid query parameters"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn list_documents(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListDocumentsQuery>,
) -> Result<Json<Vec<DocumentStatusResponse>>, AppError> {
    debug!(
        "Listing documents: user_id={:?}, user_email={:?}, status={:?}, limit={}, offset={}",
        query.user_id, query.user_email, query.status, query.limit, query.offset
    );

    // Parse status if provided
    let status = if let Some(status_str) = &query.status {
        Some(
            serde_json::from_value(serde_json::json!(status_str)).map_err(|e| {
                error!("Invalid status string: {}", e);
                AppError::ValidationError(format!("Invalid status: {}", status_str))
            })?,
        )
    } else {
        None
    };

    // Query documents with filters
    let records = state
        .document_db
        .list_documents(
            query.user_id.as_deref(),
            query.user_email.as_deref(),
            status,
            query.limit,
            query.offset,
        )
        .await?;

    // Convert to responses with fresh presigned URLs
    let mut responses = Vec::new();
    for record in records {
        // Regenerate presigned URL for fresh access
        let fresh_s3_url = state
            .s3_service
            .get_presigned_url(&record.s3_key, 7 * 24 * 3600)
            .await
            .unwrap_or_else(|e| {
                error!("Failed to generate presigned URL: {}", e);
                record.s3_url.clone()
            });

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

        responses.push(DocumentStatusResponse {
            id: record.id,
            status: record.status,
            progress_percentage,
            s3_key: record.s3_key,
            s3_url: fresh_s3_url,
            filename: record.filename,
            error_message: record.error_message,
            retry_count: record.retry_count,
            created_at: record.created_at,
            updated_at: record.updated_at,
            ocr_text: record.ocr_text,
            ocr_metadata: record.ocr_metadata,
            deal_tape_data: record.deal_tape_data,
            progress,
            deal_extraction: record.deal_extraction,
            deal_extraction_error,
            total_processing_time_seconds: Some(total_processing_time_seconds),
        });
    }

    debug!("Returning {} documents", responses.len());
    Ok(Json(responses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_batch_status_query_parsing() {
        // Test single ID
        let query = BatchStatusQuery {
            ids: "550e8400-e29b-41d4-a716-446655440000".to_string(),
        };
        let parsed_ids: Vec<Uuid> = query
            .ids
            .split(',')
            .filter_map(|id_str| id_str.trim().parse::<Uuid>().ok())
            .collect();
        assert_eq!(parsed_ids.len(), 1);

        // Test multiple IDs
        let query = BatchStatusQuery {
            ids: "550e8400-e29b-41d4-a716-446655440000,550e8400-e29b-41d4-a716-446655440001"
                .to_string(),
        };
        let parsed_ids: Vec<Uuid> = query
            .ids
            .split(',')
            .filter_map(|id_str| id_str.trim().parse::<Uuid>().ok())
            .collect();
        assert_eq!(parsed_ids.len(), 2);

        // Test invalid IDs (should be filtered out)
        let query = BatchStatusQuery {
            ids: "invalid-id,550e8400-e29b-41d4-a716-446655440000,another-invalid".to_string(),
        };
        let parsed_ids: Vec<Uuid> = query
            .ids
            .split(',')
            .filter_map(|id_str| id_str.trim().parse::<Uuid>().ok())
            .collect();
        assert_eq!(parsed_ids.len(), 1);
    }
}
