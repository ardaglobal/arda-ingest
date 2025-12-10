use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use std::sync::Arc;
use tracing::info;

use crate::{
    error::AppError,
    models::{
        collateral_item::{CollateralItemQuery, CollateralItemQueryResponse},
        collateral_query::{CollateralQuery, CollateralQueryResponse},
    },
    state::AppState,
};

/// List all collaterals with filtering and pagination
///
/// This endpoint queries collaterals across all Security Agreement and Credit Agreement documents
/// with support for filtering by entity names, collateral types, and full-text search.
#[utoipa::path(
    get,
    path = "/api/v1/collaterals",
    params(
        CollateralQuery
    ),
    responses(
        (status = 200, description = "Collaterals retrieved successfully", body = CollateralQueryResponse),
        (status = 400, description = "Invalid query parameters"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "collaterals"
)]
pub async fn list_collaterals(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CollateralQuery>,
) -> Result<(StatusCode, Json<CollateralQueryResponse>), AppError> {
    info!("Listing collaterals with filters: {:?}", query);

    // Query collaterals with all filters from dedicated collaterals table
    let (collaterals, total) = state
        .document_db
        .query_collaterals_from_table(&query)
        .await?;

    let count = collaterals.len();

    info!(
        "Retrieved {} collaterals (total: {}) with filters",
        count, total
    );

    Ok((
        StatusCode::OK,
        Json(CollateralQueryResponse {
            collaterals,
            total,
            count,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// List collaterals for a specific document
///
/// This endpoint queries collaterals for a specific Security Agreement or Credit Agreement document
/// with support for filtering by entity names, collateral types, and full-text search.
#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/collaterals",
    params(
        ("id" = String, Path, description = "Document ID"),
        CollateralQuery
    ),
    responses(
        (status = 200, description = "Document collaterals retrieved successfully", body = CollateralQueryResponse),
        (status = 400, description = "Invalid query parameters"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "collaterals"
)]
pub async fn list_document_collaterals(
    State(state): State<Arc<AppState>>,
    Path(document_id): Path<String>,
    Query(mut query): Query<CollateralQuery>,
) -> Result<(StatusCode, Json<CollateralQueryResponse>), AppError> {
    info!(
        "Listing collaterals for document {} with filters: {:?}",
        document_id, query
    );

    // Override document_id from path parameter
    query.document_id = Some(document_id.clone());

    // Query collaterals with all filters from dedicated collaterals table
    let (collaterals, total) = state
        .document_db
        .query_collaterals_from_table(&query)
        .await?;

    let count = collaterals.len();

    info!(
        "Retrieved {} collaterals (total: {}) for document {}",
        count, total, document_id
    );

    Ok((
        StatusCode::OK,
        Json(CollateralQueryResponse {
            collaterals,
            total,
            count,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// Re-process and store collaterals for an existing document
///
/// This endpoint is useful for testing - it re-runs collateral storage
/// on a document's existing extraction results without re-uploading.
#[utoipa::path(
    post,
    path = "/api/v1/documents/{id}/reprocess-collaterals",
    params(
        ("id" = String, Path, description = "Document UUID")
    ),
    responses(
        (status = 200, description = "Collaterals reprocessed successfully"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "collaterals"
)]
pub async fn reprocess_collaterals(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    info!("Re-processing collaterals for document {}", id);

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
    let extraction_results = document.extraction_results.as_ref().ok_or_else(|| {
        AppError::ValidationError("Document has no extraction results to process".to_string())
    })?;

    if extraction_results.is_empty() {
        return Err(AppError::ValidationError(
            "Document has no extraction results to process".to_string(),
        ));
    }

    // Re-run collateral storage
    let count = state
        .document_db
        .store_collaterals(&document_id, &document.user_id, extraction_results)
        .await?;

    info!(
        "Successfully re-processed and stored {} collateral packages for document {}",
        count, id
    );

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "message": "Collaterals reprocessed successfully",
            "document_id": id,
            "collaterals_stored": count
        })),
    ))
}

/// List all collateral items with filtering and pagination
///
/// This endpoint queries individual collateral items across all documents
/// with support for filtering by entity names, collateral types, and full-text search.
/// Used for double pledge detection and collateral analysis.
#[utoipa::path(
    get,
    path = "/api/v1/collateral-items",
    params(
        CollateralItemQuery
    ),
    responses(
        (status = 200, description = "Collateral items retrieved successfully", body = CollateralItemQueryResponse),
        (status = 400, description = "Invalid query parameters"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "collateral_items"
)]
pub async fn list_collateral_items(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CollateralItemQuery>,
) -> Result<(StatusCode, Json<CollateralItemQueryResponse>), AppError> {
    info!("Listing collateral items with filters: {:?}", query);

    // Query collateral items with all filters from dedicated table
    let (items, total) = state
        .document_db
        .query_collateral_items_from_table(&query)
        .await?;

    let count = items.len();

    info!(
        "Retrieved {} collateral items (total: {}) with filters",
        count, total
    );

    Ok((
        StatusCode::OK,
        Json(CollateralItemQueryResponse {
            items,
            total,
            count,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// List collateral items for a specific document
///
/// This endpoint queries individual collateral items for a specific document
/// with support for filtering by collateral types and full-text search.
#[utoipa::path(
    get,
    path = "/api/v1/documents/{id}/collateral-items",
    params(
        ("id" = String, Path, description = "Document ID"),
        CollateralItemQuery
    ),
    responses(
        (status = 200, description = "Document collateral items retrieved successfully", body = CollateralItemQueryResponse),
        (status = 400, description = "Invalid query parameters"),
        (status = 404, description = "Document not found"),
        (status = 500, description = "Internal server error"),
    ),
    tag = "collateral_items"
)]
pub async fn list_document_collateral_items(
    State(state): State<Arc<AppState>>,
    Path(document_id): Path<String>,
    Query(mut query): Query<CollateralItemQuery>,
) -> Result<(StatusCode, Json<CollateralItemQueryResponse>), AppError> {
    info!(
        "Listing collateral items for document {} with filters: {:?}",
        document_id, query
    );

    // Override document_id from path parameter
    query.document_id = Some(document_id.clone());

    // Query collateral items with all filters from dedicated table
    let (items, total) = state
        .document_db
        .query_collateral_items_from_table(&query)
        .await?;

    let count = items.len();

    info!(
        "Retrieved {} collateral items (total: {}) for document {}",
        count, total, document_id
    );

    Ok((
        StatusCode::OK,
        Json(CollateralItemQueryResponse {
            items,
            total,
            count,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}
