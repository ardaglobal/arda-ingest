use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::loan_tape::{
        ListLoanTapeEntriesQuery, LoanTapeEntriesResponse, LoanTapeEntry,
    },
    state::AppState,
};

/// Get a specific loan tape entry
///
/// This endpoint retrieves a single loan tape entry by its ID
#[utoipa::path(
    get,
    path = "/api/v1/loan-tapes/entries/{id}",
    params(
        ("id" = Uuid, Path, description = "Loan tape entry ID")
    ),
    responses(
        (status = 200, description = "Loan tape entry retrieved successfully", body = LoanTapeEntry),
        (status = 404, description = "Loan tape entry not found"),
    ),
    tag = "loan-tapes"
)]
pub async fn get_loan_tape_entry(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<LoanTapeEntry>), AppError> {
    info!("Getting loan tape entry {}", id);

    let entry = state
        .document_db
        .get_loan_tape_entry(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Loan tape entry not found: {}", id)))?;

    Ok((StatusCode::OK, Json(entry)))
}

/// List loan tape entries
///
/// This endpoint lists loan tape entries with optional filtering and pagination
#[utoipa::path(
    get,
    path = "/api/v1/loan-tapes/entries",
    params(
        ListLoanTapeEntriesQuery
    ),
    responses(
        (status = 200, description = "Loan tape entries retrieved successfully", body = LoanTapeEntriesResponse),
        (status = 400, description = "Invalid query parameters"),
    ),
    tag = "loan-tapes"
)]
pub async fn list_loan_tape_entries(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListLoanTapeEntriesQuery>,
) -> Result<(StatusCode, Json<LoanTapeEntriesResponse>), AppError> {
    info!("Listing loan tape entries with filters: {:?}", query);

    // For now, we need to get user_id from somewhere
    // In production, this would come from authentication
    // For this implementation, we'll require source_document_id
    let user_id = if let Some(source_doc_id) = &query.source_document_id {
        let document = state
            .document_db
            .get_document(source_doc_id)
            .await?
            .ok_or_else(|| {
                AppError::NotFound(format!("Source document not found: {}", source_doc_id))
            })?;
        document.user_id
    } else {
        return Err(AppError::ValidationError(
            "Must provide source_document_id".to_string(),
        ));
    };

    let (entries, total) = state
        .document_db
        .list_loan_tape_entries(&user_id, &query)
        .await?;

    info!("Found {} loan tape entries (total: {})", entries.len(), total);

    Ok((
        StatusCode::OK,
        Json(LoanTapeEntriesResponse {
            entries,
            total,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// Get loan tape entries for a source document
///
/// This endpoint retrieves all loan tape entries from a specific uploaded loan tape file
#[utoipa::path(
    get,
    path = "/api/v1/loan-tapes/{source_document_id}/entries",
    params(
        ("source_document_id" = Uuid, Path, description = "Source loan tape document ID")
    ),
    responses(
        (status = 200, description = "Loan tape entries retrieved successfully", body = Vec<LoanTapeEntry>),
        (status = 404, description = "Source document not found"),
    ),
    tag = "loan-tapes"
)]
pub async fn get_entries_by_source(
    State(state): State<Arc<AppState>>,
    Path(source_document_id): Path<Uuid>,
) -> Result<(StatusCode, Json<Vec<LoanTapeEntry>>), AppError> {
    info!(
        "Getting loan tape entries for source document {}",
        source_document_id
    );

    // Verify source document exists
    let _document = state
        .document_db
        .get_document(&source_document_id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!("Source document not found: {}", source_document_id))
        })?;

    let entries = state
        .document_db
        .get_loan_tape_entries_by_source(&source_document_id)
        .await?;

    info!(
        "Found {} loan tape entries for source document {}",
        entries.len(),
        source_document_id
    );

    Ok((StatusCode::OK, Json(entries)))
}
