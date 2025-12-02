use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        correlation::{
            AssociationActionResponse, AssociationType, CreateManualAssociationRequest,
            DocumentLoanTapeAssociation, DocumentMatchSuggestions, GetMatchSuggestionsRequest,
            ListAssociationsQuery, ListAssociationsResponse, MatchSuggestionsResponse,
        },
        deal_extraction::DealExtractionResult,
    },
    state::AppState,
};

/// Generate match suggestions for documents
///
/// This endpoint analyzes documents and suggests matches with loan tape entries
/// based on extracted data (deal IDs, party names, amounts, etc.)
#[utoipa::path(
    post,
    path = "/api/v1/correlations/suggest",
    request_body = GetMatchSuggestionsRequest,
    responses(
        (status = 200, description = "Match suggestions generated successfully", body = MatchSuggestionsResponse),
        (status = 400, description = "Invalid request"),
        (status = 404, description = "Document or loan tape not found"),
    ),
    tag = "correlation"
)]
pub async fn suggest_matches(
    State(state): State<Arc<AppState>>,
    Json(request): Json<GetMatchSuggestionsRequest>,
) -> Result<(StatusCode, Json<MatchSuggestionsResponse>), AppError> {
    info!(
        "Generating match suggestions for {} documents",
        request.document_ids.len()
    );

    let mut all_suggestions = Vec::new();
    let mut total_suggestions = 0;

    for document_id in &request.document_ids {
        // Get document
        let document = state
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Document not found: {}", document_id)))?;

        // Get document extraction
        let deal_extraction: DealExtractionResult = match document.deal_extraction {
            Some(json) => serde_json::from_value(json).map_err(|e| {
                error!("Failed to deserialize deal extraction: {}", e);
                AppError::InternalError("Failed to deserialize deal extraction".to_string())
            })?,
            None => {
                warn!("Document {} has no deal extraction data", document_id);
                continue;
            }
        };

        // Get loan tape entries to match against
        let loan_tape_entries = if let Some(loan_tape_doc_id) = &request.loan_tape_document_id {
            state
                .document_db
                .get_loan_tape_entries_by_source(loan_tape_doc_id)
                .await?
        } else {
            // Get all entries for this user
            let user_id = &document.user_id;
            let query = crate::models::loan_tape::ListLoanTapeEntriesQuery {
                source_document_id: None,
                correlation_status: None,
                limit: 1000, // Get up to 1000 entries
                offset: 0,
            };
            state
                .document_db
                .list_loan_tape_entries(user_id, &query)
                .await?
                .0
        };

        // Generate suggestions
        let suggestions = state
            .correlation_service
            .suggest_matches(
                document_id,
                &deal_extraction,
                &loan_tape_entries,
                &document.user_id,
                request.min_confidence,
            )
            .await?;

        let has_high_confidence = suggestions
            .iter()
            .any(|s| s.confidence_score.unwrap_or(0.0) >= 0.75);

        all_suggestions.push(DocumentMatchSuggestions {
            document_id: *document_id,
            suggestion_count: suggestions.len(),
            has_high_confidence_match: has_high_confidence,
            suggestions,
        });

        total_suggestions += all_suggestions.last().unwrap().suggestion_count;
    }

    let response = MatchSuggestionsResponse {
        documents: all_suggestions,
        total_documents: request.document_ids.len(),
        total_suggestions,
    };

    info!(
        "Generated {} total suggestions across {} documents",
        total_suggestions,
        request.document_ids.len()
    );

    Ok((StatusCode::OK, Json(response)))
}

/// Confirm a suggested association
///
/// This endpoint confirms a match suggestion, marking it as validated by the user
#[utoipa::path(
    post,
    path = "/api/v1/correlations/{id}/confirm",
    params(
        ("id" = Uuid, Path, description = "Association ID to confirm")
    ),
    responses(
        (status = 200, description = "Association confirmed successfully", body = AssociationActionResponse),
        (status = 404, description = "Association not found"),
    ),
    tag = "correlation"
)]
pub async fn confirm_association(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<AssociationActionResponse>), AppError> {
    info!("Confirming association {}", id);

    // Get the association to check ownership
    let association = state
        .document_db
        .get_association(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Association not found: {}", id)))?;

    // For now, we'll use the user_id from the association itself
    // In a production system, you'd extract this from authentication headers
    let user_id = association.user_id.clone();

    // Confirm the association
    let confirmed_association = state
        .correlation_service
        .confirm_association(&id, &user_id)
        .await?;

    info!("Successfully confirmed association {}", id);

    Ok((
        StatusCode::OK,
        Json(AssociationActionResponse {
            success: true,
            association: Some(confirmed_association),
            error: None,
        }),
    ))
}

/// Reject a suggested association
///
/// This endpoint rejects a match suggestion, marking it as incorrect
#[utoipa::path(
    post,
    path = "/api/v1/correlations/{id}/reject",
    params(
        ("id" = Uuid, Path, description = "Association ID to reject")
    ),
    responses(
        (status = 200, description = "Association rejected successfully", body = AssociationActionResponse),
        (status = 404, description = "Association not found"),
    ),
    tag = "correlation"
)]
pub async fn reject_association(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<AssociationActionResponse>), AppError> {
    info!("Rejecting association {}", id);

    // Get the association to check ownership
    let association = state
        .document_db
        .get_association(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Association not found: {}", id)))?;

    let user_id = association.user_id.clone();

    // Reject the association
    let rejected_association = state
        .correlation_service
        .reject_association(&id, &user_id)
        .await?;

    info!("Successfully rejected association {}", id);

    Ok((
        StatusCode::OK,
        Json(AssociationActionResponse {
            success: true,
            association: Some(rejected_association),
            error: None,
        }),
    ))
}

/// Create a manual association
///
/// This endpoint allows users to manually link a document to a loan tape entry
#[utoipa::path(
    post,
    path = "/api/v1/correlations/manual",
    request_body = CreateManualAssociationRequest,
    responses(
        (status = 201, description = "Manual association created successfully", body = DocumentLoanTapeAssociation),
        (status = 404, description = "Document or loan tape entry not found"),
    ),
    tag = "correlation"
)]
pub async fn create_manual_association(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateManualAssociationRequest>,
) -> Result<(StatusCode, Json<DocumentLoanTapeAssociation>), AppError> {
    info!(
        "Creating manual association: document {} <-> entry {}",
        request.document_id, request.loan_tape_entry_id
    );

    // Verify document exists
    let document = state
        .document_db
        .get_document(&request.document_id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!("Document not found: {}", request.document_id))
        })?;

    // Verify loan tape entry exists
    let _entry = state
        .document_db
        .get_loan_tape_entry(&request.loan_tape_entry_id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Loan tape entry not found: {}",
                request.loan_tape_entry_id
            ))
        })?;

    // Create manual association
    let mut association = state
        .correlation_service
        .create_manual_association(
            &request.document_id,
            &request.loan_tape_entry_id,
            &document.user_id,
            request.association_type,
        )
        .await?;

    // Add notes if provided
    if let Some(notes) = request.notes {
        association.notes = Some(notes);
        state
            .document_db
            .update_association(&association)
            .await?;
    }

    info!(
        "Successfully created manual association: {}",
        association.id
    );

    Ok((StatusCode::CREATED, Json(association)))
}

/// List associations
///
/// This endpoint lists all associations with optional filtering
#[utoipa::path(
    get,
    path = "/api/v1/correlations",
    params(
        ListAssociationsQuery
    ),
    responses(
        (status = 200, description = "Associations retrieved successfully", body = ListAssociationsResponse),
    ),
    tag = "correlation"
)]
pub async fn list_associations(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListAssociationsQuery>,
) -> Result<(StatusCode, Json<ListAssociationsResponse>), AppError> {
    info!("Listing associations with filters: {:?}", query);

    // For now, we'll need to get user_id from somewhere
    // In production, this would come from authentication
    // For this implementation, we'll require document_id or loan_tape_entry_id
    let user_id = if let Some(doc_id) = &query.document_id {
        let document = state
            .document_db
            .get_document(doc_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Document not found: {}", doc_id)))?;
        document.user_id
    } else if let Some(entry_id) = &query.loan_tape_entry_id {
        let entry = state
            .document_db
            .get_loan_tape_entry(entry_id)
            .await?
            .ok_or_else(|| {
                AppError::NotFound(format!("Loan tape entry not found: {}", entry_id))
            })?;
        entry.user_id
    } else {
        return Err(AppError::ValidationError(
            "Must provide either document_id or loan_tape_entry_id".to_string(),
        ));
    };

    let (associations, total) = state
        .document_db
        .list_associations(&user_id, &query)
        .await?;

    info!("Found {} associations (total: {})", associations.len(), total);

    Ok((
        StatusCode::OK,
        Json(ListAssociationsResponse {
            associations,
            total,
            limit: query.limit,
            offset: query.offset,
        }),
    ))
}

/// Get associations for a specific document
///
/// This endpoint retrieves all associations for a given document
#[utoipa::path(
    get,
    path = "/api/v1/correlations/document/{id}",
    params(
        ("id" = Uuid, Path, description = "Document ID")
    ),
    responses(
        (status = 200, description = "Associations retrieved successfully", body = Vec<DocumentLoanTapeAssociation>),
        (status = 404, description = "Document not found"),
    ),
    tag = "correlation"
)]
pub async fn get_document_associations(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Vec<DocumentLoanTapeAssociation>>), AppError> {
    info!("Getting associations for document {}", id);

    // Verify document exists
    let _document = state
        .document_db
        .get_document(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Document not found: {}", id)))?;

    let associations = state
        .document_db
        .get_associations_by_document(&id)
        .await?;

    info!("Found {} associations for document {}", associations.len(), id);

    Ok((StatusCode::OK, Json(associations)))
}

/// Get associations for a specific loan tape entry
///
/// This endpoint retrieves all associations for a given loan tape entry
#[utoipa::path(
    get,
    path = "/api/v1/correlations/loan-tape-entry/{id}",
    params(
        ("id" = Uuid, Path, description = "Loan tape entry ID")
    ),
    responses(
        (status = 200, description = "Associations retrieved successfully", body = Vec<DocumentLoanTapeAssociation>),
        (status = 404, description = "Loan tape entry not found"),
    ),
    tag = "correlation"
)]
pub async fn get_entry_associations(
    State(state): State<Arc<AppState>>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Vec<DocumentLoanTapeAssociation>>), AppError> {
    info!("Getting associations for loan tape entry {}", id);

    // Verify entry exists
    let _entry = state
        .document_db
        .get_loan_tape_entry(&id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("Loan tape entry not found: {}", id)))?;

    let associations = state
        .document_db
        .get_associations_by_entry(&id)
        .await?;

    info!(
        "Found {} associations for loan tape entry {}",
        associations.len(),
        id
    );

    Ok((StatusCode::OK, Json(associations)))
}
