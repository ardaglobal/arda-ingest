use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

/// Response from document cancellation
#[derive(Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CancelResponse {
    /// Whether the cancellation was successful
    pub success: bool,
    /// Descriptive message about the cancellation
    pub message: String,
    /// The document ID that was cancelled
    pub document_id: Uuid,
}

/// Cancel document processing and delete all associated resources
///
/// This endpoint:
/// 1. Checks if the document exists and can be cancelled (not already complete)
/// 2. Sends a cancellation signal to any active processing task
/// 3. Deletes the S3 file
/// 4. Deletes embeddings from the database
/// 5. Deletes the document record
///
/// Cancellation is best-effort - if some cleanup steps fail (e.g., S3 delete),
/// the operation continues and logs warnings. Only a failure to delete the
/// document record itself will cause the endpoint to return an error.
#[utoipa::path(
    delete,
    path = "/api/v1/documents/{id}",
    params(
        ("id" = Uuid, Path, description = "Document UUID to cancel")
    ),
    responses(
        (status = 200, description = "Document cancelled and deleted successfully", body = CancelResponse),
        (status = 400, description = "Document cannot be cancelled (already complete)", body = CancelResponse),
        (status = 404, description = "Document not found"),
    ),
    tag = "documents"
)]
pub async fn cancel_document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<CancelResponse>), AppError> {
    info!("Received cancel request for document {}", id);

    // Step 1: Get document to check status
    let document = state
        .document_db
        .get_document(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Document not found: {}", id)))?;

    // Step 2: Check if cancellation is allowed
    if document.status == "complete" {
        warn!("Cannot cancel document {} - already complete", id);
        return Err(AppError::ValidationError(
            "Cannot cancel a document that has already completed processing".to_string(),
        ));
    }

    info!(
        "Document {} has status '{}' - proceeding with cancellation",
        id, document.status
    );

    // Step 3: Request cancellation of active task (if any)
    let task_was_cancelled = state.task_registry.cancel(&id).await;

    if task_was_cancelled {
        info!(
            "Cancellation signal sent to active task for document {}",
            id
        );
        // Give the task a moment to process the cancellation signal
        tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
    } else {
        info!(
            "No active task found for document {} - proceeding with cleanup",
            id
        );
    }

    // Step 4: Perform cleanup (best-effort)
    info!("Starting cleanup for document {}", id);

    // 4a. Delete S3 file (continue even if fails)
    match state.s3_service.delete_object(&document.s3_key).await {
        Ok(_) => info!("Successfully deleted S3 file: {}", document.s3_key),
        Err(e) => warn!(
            "Failed to delete S3 file {} (continuing cleanup): {}",
            document.s3_key, e
        ),
    }

    // 4b. Delete embeddings (continue even if fails)
    let doc_id_str = id.to_string();
    match state.document_db.delete_embeddings(&doc_id_str).await {
        Ok(count) if count > 0 => info!("Deleted {} embeddings for document {}", count, id),
        Ok(_) => info!("No embeddings found for document {}", id),
        Err(e) => warn!("Failed to delete embeddings (continuing cleanup): {}", e),
    }

    // 4c. Delete document record (fail if this fails)
    state.document_db.delete_document(&id).await?;

    info!("Successfully cancelled and cleaned up document {}", id);

    Ok((
        StatusCode::OK,
        Json(CancelResponse {
            success: true,
            message: format!("Document {} cancelled and deleted successfully", id),
            document_id: id,
        }),
    ))
}
