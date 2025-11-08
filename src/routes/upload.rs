use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    Json,
};
use bytes::Bytes;
use std::sync::Arc;
use tracing::{error, info, warn};

use crate::{
    error::AppError,
    models::document::{DocumentMetadata, DocumentResponse, DocumentStatus},
    models::document_types::DocumentType,
    state::AppState,
};

const MAX_FILE_SIZE: u64 = 1024 * 1024 * 1024; // 1GB

/// Upload a document
///
/// Accepts a document upload and returns immediately with a document ID.
/// The actual S3 upload happens asynchronously in the background.
#[utoipa::path(
    post,
    path = "/api/v1/documents/upload",
    request_body(content = inline(MultipartFormData), content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Document accepted for upload", body = DocumentResponse),
        (status = 400, description = "Invalid request"),
        (status = 413, description = "File too large"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn upload_document(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<DocumentResponse>), AppError> {
    info!("Received document upload request");

    let mut file_data: Option<Vec<u8>> = None;
    let mut filename: Option<String> = None;
    let mut content_type: Option<String> = None;
    let mut document_type: Option<DocumentType> = None;

    // Parse multipart form data
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::InvalidFile(format!("Failed to read multipart field: {}", e)))?
    {
        let field_name = field.name().unwrap_or("unknown").to_string();

        match field_name.as_str() {
            "file" => {
                filename = field
                    .file_name()
                    .map(|s| s.to_string())
                    .or(Some("unnamed_file".to_string()));

                content_type = field
                    .content_type()
                    .map(|s| s.to_string())
                    .or(Some("application/octet-stream".to_string()));

                let data = field
                    .bytes()
                    .await
                    .map_err(|e| AppError::InvalidFile(format!("Failed to read file data: {}", e)))?
                    .to_vec();

                // Check file size
                if data.len() as u64 > MAX_FILE_SIZE {
                    return Err(AppError::FileTooLarge(format!(
                        "File size {} bytes exceeds maximum of {} bytes",
                        data.len(),
                        MAX_FILE_SIZE
                    )));
                }

                file_data = Some(data);
            }
            "document_type" => {
                let doc_type_str = field
                    .text()
                    .await
                    .map_err(|e| {
                        AppError::InvalidFile(format!("Failed to read document_type: {}", e))
                    })?;

                // Parse document type from string
                if !doc_type_str.is_empty() {
                    document_type = DocumentType::from_str(&doc_type_str);
                    if document_type.is_none() {
                        warn!("Invalid document_type '{}', will use Generic", doc_type_str);
                        document_type = Some(DocumentType::Generic);
                    }
                }
            }
            _ => {
                warn!("Unexpected field: {}", field_name);
            }
        }
    }

    // Validate we received a file
    let file_data =
        file_data.ok_or_else(|| AppError::InvalidFile("No file provided".to_string()))?;
    let filename =
        filename.ok_or_else(|| AppError::InvalidFile("No filename provided".to_string()))?;
    let content_type = content_type
        .ok_or_else(|| AppError::InvalidFile("No content type provided".to_string()))?;

    // Create document metadata
    let doc_metadata = DocumentMetadata::new(filename, content_type, file_data);

    // Use Generic as default if no document_type specified
    let document_type = document_type.unwrap_or(DocumentType::Generic);

    info!(
        "Document accepted: id={}, filename={}, size={} bytes, type={:?}",
        doc_metadata.id, doc_metadata.filename, doc_metadata.size_bytes, document_type
    );

    // Prepare response immediately
    let response = doc_metadata.to_response(DocumentStatus::Uploading);

    // Spawn background task for S3 upload and OCR pipeline
    let doc_id = doc_metadata.id;
    let s3_key = doc_metadata.s3_key.clone();
    let filename_clone = doc_metadata.filename.clone();
    let size_bytes = doc_metadata.size_bytes;
    let content_type_clone = doc_metadata.content_type.clone();
    let data_bytes = Bytes::from(doc_metadata.data);
    let state_clone = state.clone();
    let document_type_clone = document_type;

    tokio::spawn(async move {
        info!("Starting background processing for document: {}", doc_id);

        // Step 1: Upload to S3 first, then generate presigned URL
        let s3_uploaded = match state_clone
            .s3_service
            .upload_file(&s3_key, data_bytes.clone(), &content_type_clone)
            .await
        {
            Ok(_) => {
                info!("Successfully uploaded document to S3: {}", doc_id);
                true
            }
            Err(e) => {
                warn!("S3 upload failed (continuing with OCR anyway): {}", e);
                false
            }
        };

        // Generate presigned URL (7 days expiry)
        let s3_url = if s3_uploaded {
            state_clone
                .s3_service
                .get_presigned_url(&s3_key, 7 * 24 * 3600)
                .await
                .unwrap_or_else(|e| {
                    warn!("Failed to generate presigned URL: {}", e);
                    state_clone.s3_service.get_object_url(&s3_key)
                })
        } else {
            state_clone.s3_service.get_object_url(&s3_key)
        };

        info!("Document will be accessible at: {}", s3_url);

        // Step 2: Create document record in database
        match state_clone
            .document_db
            .create_document(
                doc_id,
                s3_key.clone(),
                s3_url.clone(),
                filename_clone.clone(),
                size_bytes,
                content_type_clone.clone(),
                Some(document_type_clone.as_str().to_string()),
            )
            .await
        {
            Ok(_) => {
                info!("Created document record in database: {}", doc_id);
            }
            Err(e) => {
                error!("Failed to create document record in database: {}", e);
                // Continue anyway - we can still process OCR
            }
        }

        // Step 3: Start OCR pipeline
        // Pass the in-memory bytes and document_type to orchestrator for OCR processing
        info!("Starting OCR pipeline for document: {} (S3: {}, type: {:?})", doc_id, if s3_uploaded { "uploaded" } else { "skipped" }, document_type_clone);
        state_clone
            .orchestrator
            .start_ocr_pipeline_with_bytes(doc_id, data_bytes.to_vec(), filename_clone, Some(document_type_clone))
            .await;
    });

    // Return immediately with 200 status
    Ok((StatusCode::OK, Json(response)))
}

// Helper struct for OpenAPI documentation
#[derive(serde::Deserialize, utoipa::ToSchema)]
struct MultipartFormData {
    /// The document file to upload
    #[schema(format = "binary")]
    file: String,

    /// Optional document type (credit_agreement, fee_letter, security_agreement, guaranty, assignment, participation, legal_opinion, or generic)
    /// If not provided, defaults to generic
    document_type: Option<String>,
}
