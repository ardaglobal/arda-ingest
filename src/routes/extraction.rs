use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{debug, info};
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

/// Response for extraction confirmation
#[derive(Debug, Serialize, Deserialize)]
pub struct ConfirmExtractionResponse {
    /// Success message
    pub message: String,
    /// Document ID
    pub document_id: String,
    /// New status after confirmation
    pub status: String,
}

/// Confirm extraction results and trigger ARDA Credit Server insertion
///
/// Called after user reviews extraction results and confirms they want to proceed
/// with inserting the data into PostgreSQL via ARDA Credit Server.
///
/// The document must be in `pending_user_review` status for this endpoint to work.
#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/confirm-extraction",
    params(
        ("id" = Uuid, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Extraction confirmed and data inserted", body = ConfirmExtractionResponse),
        (status = 400, description = "Document not in pending_user_review status"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error or ARDA API error")
    ),
    tag = "documents"
)]
pub async fn confirm_extraction(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ConfirmExtractionResponse>, AppError> {
    info!("User confirming extraction for document: {}", id);

    // Call orchestrator to confirm and insert
    state
        .orchestrator
        .confirm_and_insert_extraction(&id)
        .await?;

    debug!(
        "Extraction confirmed and inserted successfully for document: {}",
        id
    );

    Ok(Json(ConfirmExtractionResponse {
        message: "Extraction confirmed and data successfully inserted into database".to_string(),
        document_id: id.to_string(),
        status: "complete".to_string(),
    }))
}

/// Skip insertion and mark document as complete (for testing)
///
/// This endpoint allows skipping the ARDA Credit Server insertion step
/// and directly marking the document as complete. Useful for testing the UI
/// without actually inserting data into PostgreSQL.
#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/skip-insertion",
    params(
        ("id" = Uuid, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Document marked as complete without insertion", body = ConfirmExtractionResponse),
        (status = 400, description = "Document not in pending_user_review status"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn skip_insertion(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<Json<ConfirmExtractionResponse>, AppError> {
    info!("Skipping insertion for document: {} (testing mode)", id);

    // Just update the status to complete without inserting
    state.orchestrator.skip_insertion(&id).await?;

    debug!(
        "Document marked as complete (skipped insertion) for document: {}",
        id
    );

    Ok(Json(ConfirmExtractionResponse {
        message: "Document marked as complete (insertion skipped for testing)".to_string(),
        document_id: id.to_string(),
        status: "complete".to_string(),
    }))
}
