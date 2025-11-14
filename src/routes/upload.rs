use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    Json,
};
use bytes::Bytes;
use std::sync::Arc;
use tracing::{error, info, warn};
use uuid;

use crate::{
    error::AppError,
    models::document::{BatchUploadResponse, DocumentMetadata, DocumentResponse, DocumentStatus},
    services::batch_processor::BatchDocument,
    state::AppState,
};

const MAX_FILE_SIZE: u64 = 1024 * 1024 * 1024; // 1GB

/// Detect if a file is a deal tape (Excel/CSV) based on extension
fn is_deal_tape(filename: &str) -> bool {
    let extension = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase();

    matches!(extension.as_str(), "xlsx" | "xls" | "csv")
}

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

    info!(
        "Document accepted: id={}, filename={}, size={} bytes",
        doc_metadata.id, doc_metadata.filename, doc_metadata.size_bytes
    );

    // Create database record FIRST (before background task) to avoid race condition
    let doc_id = doc_metadata.id;
    let s3_key = doc_metadata.s3_key.clone();
    let placeholder_url = state.s3_service.get_object_url(&s3_key);

    state
        .document_db
        .create_document(
            doc_id,
            s3_key.clone(),
            placeholder_url.clone(),
            doc_metadata.filename.clone(),
            doc_metadata.size_bytes,
            doc_metadata.content_type.clone(),
            None,
        )
        .await
        .map_err(|e| {
            error!("Failed to create document record: {}", e);
            e
        })?;

    info!("Created initial document record: {}", doc_id);

    // Prepare response
    let response = doc_metadata.to_response(DocumentStatus::Uploading);

    // Spawn background task for S3 upload and pipeline processing
    let filename_clone = doc_metadata.filename.clone();
    let _size_bytes = doc_metadata.size_bytes;
    let content_type_clone = doc_metadata.content_type.clone();
    let data_bytes = Bytes::from(doc_metadata.data);
    let state_clone = state.clone();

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

        // Update S3 URL in database record (record was already created before background task)
        // Note: We don't need to update here as the URL will be updated during pipeline processing

        // Step 2: Route based on file type
        if is_deal_tape(&filename_clone) {
            info!("Detected deal tape file, starting deal tape processing: {}", filename_clone);

            // Get originator_id from config or use a default placeholder
            let originator_id = state_clone
                .config
                .default_originator_id
                .unwrap_or_else(|| {
                    warn!("No DEFAULT_ORIGINATOR_ID configured, using placeholder UUID");
                    uuid::Uuid::nil()
                });

            state_clone
                .orchestrator
                .process_deal_tape(doc_id, data_bytes.to_vec(), filename_clone, originator_id)
                .await;
        } else {
            // Start OCR pipeline for PDF/image documents
            // Document type will be automatically inferred during extraction
            info!("Starting OCR pipeline for document: {} (S3: {})", doc_id, if s3_uploaded { "uploaded" } else { "skipped" });
            state_clone
                .orchestrator
                .start_ocr_pipeline_with_bytes(doc_id, data_bytes.to_vec(), filename_clone)
                .await;
        }
    });

    // Return immediately with 200 status
    Ok((StatusCode::OK, Json(response)))
}

/// Upload multiple documents in a batch
///
/// Accepts multiple document uploads and returns immediately with all document IDs.
/// Documents are processed in parallel with bounded concurrency in the background.
#[utoipa::path(
    post,
    path = "/api/v1/documents/upload/batch",
    request_body(content = inline(MultipartFormData), content_type = "multipart/form-data"),
    responses(
        (status = 200, description = "Documents accepted for upload", body = BatchUploadResponse),
        (status = 400, description = "Invalid request"),
        (status = 413, description = "File too large"),
        (status = 500, description = "Internal server error")
    ),
    tag = "documents"
)]
pub async fn upload_documents_batch(
    State(state): State<Arc<AppState>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<BatchUploadResponse>), AppError> {
    info!("Received batch document upload request");

    let mut documents: Vec<DocumentMetadata> = Vec::new();
    let mut file_index = 0;

    // Parse multipart form data
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::InvalidFile(format!("Failed to read multipart field: {}", e)))?
    {
        let field_name = field.name().unwrap_or("unknown").to_string();

        if field_name == "file" {
            // Extract file data
            let filename = field
                .file_name()
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("unnamed_file_{}", file_index));

            let content_type = field
                .content_type()
                .map(|s| s.to_string())
                .unwrap_or_else(|| "application/octet-stream".to_string());

            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::InvalidFile(format!("Failed to read file data: {}", e)))?
                .to_vec();

            // Check file size
            if data.len() as u64 > MAX_FILE_SIZE {
                warn!(
                    "File {} exceeds maximum size, skipping (size: {} bytes)",
                    filename,
                    data.len()
                );
                continue;
            }

            let doc_metadata = DocumentMetadata::new(filename, content_type, data);
            documents.push(doc_metadata);
            file_index += 1;
        } else {
            warn!("Unexpected field in batch upload: {}", field_name);
        }
    }

    // Validate we received at least one file
    if documents.is_empty() {
        return Err(AppError::InvalidFile(
            "No files provided in batch upload".to_string(),
        ));
    }

    info!(
        "Batch upload accepted: {} documents",
        documents.len()
    );

    // Prepare response with all document metadata
    let responses: Vec<DocumentResponse> = documents
        .iter()
        .map(|doc| doc.to_response(DocumentStatus::Uploading))
        .collect();

    let batch_response = BatchUploadResponse::new(responses);

    // Prepare documents for batch processing
    let mut batch_documents = Vec::new();

    for doc_metadata in documents {
        let doc_id = doc_metadata.id;
        let s3_key = doc_metadata.s3_key.clone();
        let filename = doc_metadata.filename.clone();
        let size_bytes = doc_metadata.size_bytes;
        let content_type = doc_metadata.content_type.clone();
        let data_bytes = doc_metadata.data.clone();

        // Store for batch processing
        batch_documents.push((
            doc_id,
            s3_key,
            filename,
            size_bytes,
            content_type,
            data_bytes,
        ));
    }

    // Spawn background task for batch processing
    let state_clone = state.clone();
    tokio::spawn(async move {
        info!(
            "Starting background batch processing for {} documents",
            batch_documents.len()
        );

        // Parallelize S3 uploads and database operations
        let upload_tasks: Vec<_> = batch_documents
            .into_iter()
            .map(|(doc_id, s3_key, filename, size_bytes, content_type, data_bytes)| {
                let state = state_clone.clone();
                async move {
                    // Upload to S3 (parallel)
                    let s3_uploaded = match state
                        .s3_service
                        .upload_file(&s3_key, Bytes::from(data_bytes.clone()), &content_type)
                        .await
                    {
                        Ok(_) => {
                            info!("Successfully uploaded document to S3: {}", doc_id);
                            true
                        }
                        Err(e) => {
                            warn!("S3 upload failed for {} (continuing anyway): {}", doc_id, e);
                            false
                        }
                    };

                    // Generate presigned URL (parallel)
                    let s3_url = if s3_uploaded {
                        state
                            .s3_service
                            .get_presigned_url(&s3_key, 7 * 24 * 3600)
                            .await
                            .unwrap_or_else(|e| {
                                warn!("Failed to generate presigned URL: {}", e);
                                state.s3_service.get_object_url(&s3_key)
                            })
                    } else {
                        state.s3_service.get_object_url(&s3_key)
                    };

                    // Create document record in database (parallel)
                    // Document type will be inferred during extraction
                    match state
                        .document_db
                        .create_document(
                            doc_id,
                            s3_key.clone(),
                            s3_url.clone(),
                            filename.clone(),
                            size_bytes,
                            content_type.clone(),
                            None, // Document type will be inferred during extraction
                        )
                        .await
                    {
                        Ok(_) => {
                            info!("Created document record in database: {}", doc_id);
                        }
                        Err(e) => {
                            error!("Failed to create document record in database: {}", e);
                        }
                    }

                    // Get originator_id from config if this is a deal tape
                    let originator_id = if is_deal_tape(&filename) {
                        state.config.default_originator_id
                    } else {
                        None
                    };

                    // Return BatchDocument for pipeline processing
                    BatchDocument {
                        document_id: doc_id,
                        file_bytes: data_bytes,
                        document_type: None, // Document type will be inferred during extraction
                        filename,
                        originator_id,
                    }
                }
            })
            .collect();

        // Execute all uploads and DB operations in parallel
        let processed_docs = futures::future::join_all(upload_tasks).await;

        info!(
            "Completed parallel S3 uploads and DB inserts for {} documents",
            processed_docs.len()
        );

        // Process documents through pipeline with bounded concurrency
        match state_clone
            .batch_processor
            .process_batch(processed_docs)
            .await
        {
            Ok(spawned) => {
                info!(
                    "Successfully spawned {} document pipelines for batch processing",
                    spawned
                );
            }
            Err(e) => {
                error!("Failed to start batch processing: {}", e);
            }
        }
    });

    // Return immediately with 200 status
    Ok((StatusCode::OK, Json(batch_response)))
}

// Helper struct for OpenAPI documentation
#[derive(serde::Deserialize, utoipa::ToSchema)]
struct MultipartFormData {
    /// The document file to upload
    #[schema(format = "binary")]
    file: String,
}
