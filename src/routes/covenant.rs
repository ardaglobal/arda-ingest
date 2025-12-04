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

    // Query covenants with all filters from documents table
    let (covenants, total) = state
        .document_db
        .query_covenants_filtered(&query)
        .await?;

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

    // Query covenants with all filters from documents table
    let (covenants, total) = state
        .document_db
        .query_covenants_filtered(&query)
        .await?;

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
