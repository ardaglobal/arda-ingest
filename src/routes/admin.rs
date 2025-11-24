use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::info;
use uuid::Uuid;

use crate::{error::AppError, models::pipeline::PipelineStatus, state::AppState};

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateStatusRequest {
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpdateStatusResponse {
    pub message: String,
    pub document_id: String,
    pub old_status: String,
    pub new_status: String,
}

/// Admin endpoint to manually update document status
///
/// Useful for testing and debugging - allows forcing a document to any status
pub async fn update_document_status(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
    Json(request): Json<UpdateStatusRequest>,
) -> Result<Json<UpdateStatusResponse>, AppError> {
    info!(
        "Admin: Manually updating document {} to status: {}",
        id, request.status
    );

    // Get current document to check old status
    let doc = state
        .document_db
        .get_document(&id)
        .await?
        .ok_or_else(|| AppError::InvalidFile("Document not found".to_string()))?;

    let old_status = doc.status.clone();

    // Parse the new status
    let new_status = match request.status.as_str() {
        "uploaded" => PipelineStatus::Uploaded,
        "ocr_processing" => PipelineStatus::OcrProcessing,
        "ocr_complete" => PipelineStatus::OcrComplete,
        "ocr_failed" => PipelineStatus::OcrFailed,
        "sectioning" => PipelineStatus::Sectioning,
        "extracting" => PipelineStatus::Extracting,
        "validating" => PipelineStatus::Validating,
        "pending_user_review" => PipelineStatus::PendingUserReview,
        "inserting" => PipelineStatus::Inserting,
        "complete" => PipelineStatus::Complete,
        "failed" => PipelineStatus::Failed,
        _ => {
            return Err(AppError::ValidationError(format!(
                "Invalid status: {}",
                request.status
            )))
        }
    };

    // Update the status
    state.document_db.update_status(&id, new_status).await?;

    info!(
        "✅ Document {} status updated: {} -> {}",
        id, old_status, request.status
    );

    Ok(Json(UpdateStatusResponse {
        message: "Status updated successfully".to_string(),
        document_id: id.to_string(),
        old_status,
        new_status: request.status,
    }))
}
