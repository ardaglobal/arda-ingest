use axum::{
    extract::{Multipart, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use bytes::Bytes;
use std::sync::Arc;
use tracing::{error, info, warn};
use uuid;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::document::{BatchUploadResponse, DocumentMetadata, DocumentResponse, DocumentStatus},
    services::{batch_processor::BatchDocument, document_db::CreateDocumentParams},
    state::AppState,
};

const MAX_FILE_SIZE: u64 = 1024 * 1024 * 1024; // 1GB

/// Extract required user headers from the request
fn extract_user_headers(headers: &HeaderMap) -> Result<(String, String), AppError> {
    let user_id = headers
        .get("X-User-Id")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::MissingHeader("X-User-Id".to_string()))?
        .to_string();

    let user_email = headers
        .get("X-User-Email")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::MissingHeader("X-User-Email".to_string()))?
        .to_string();

    // Basic validation
    if user_id.trim().is_empty() {
        return Err(AppError::ValidationError(
            "X-User-Id cannot be empty".to_string(),
        ));
    }

    if user_email.trim().is_empty() || !user_email.contains('@') {
        return Err(AppError::ValidationError(
            "X-User-Email must be a valid email address".to_string(),
        ));
    }

    Ok((user_id, user_email))
}

/// Detect if a file is a deal tape (Excel/CSV) based on extension
fn is_deal_tape(filename: &str) -> bool {
    let extension = filename.rsplit('.').next().unwrap_or("").to_lowercase();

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
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<DocumentResponse>), AppError> {
    info!("Received document upload request");

    // Extract user information from headers
    let (user_id, user_email) = extract_user_headers(&headers)?;
    info!("Upload request from user: {} ({})", user_email, user_id);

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
            user_id.clone(),
            user_email.clone(),
            None, // company_id is optional for now
            CreateDocumentParams {
                s3_key: s3_key.clone(),
                s3_url: placeholder_url.clone(),
                filename: doc_metadata.filename.clone(),
                size_bytes: doc_metadata.size_bytes,
                content_type: doc_metadata.content_type.clone(),
                document_type: None,
            },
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
            info!(
                "Detected deal tape file, starting deal tape processing: {}",
                filename_clone
            );

            // Pass user_id for company validation and auto-creation
            state_clone
                .orchestrator
                .process_deal_tape(doc_id, data_bytes.to_vec(), filename_clone, user_id.clone())
                .await;
        } else {
            // Start OCR pipeline for PDF/image documents
            // Document type will be automatically inferred during extraction
            info!(
                "Starting OCR pipeline for document: {} (S3: {})",
                doc_id,
                if s3_uploaded { "uploaded" } else { "skipped" }
            );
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
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<BatchUploadResponse>), AppError> {
    info!("Received batch document upload request");

    // Extract user information from headers
    let (user_id, user_email) = extract_user_headers(&headers)?;
    info!(
        "Batch upload request from user: {} ({})",
        user_email, user_id
    );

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

    info!("Batch upload accepted: {} documents", documents.len());

    // Analyze CSVs for field mapping and prepare responses
    let mut responses: Vec<DocumentResponse> = Vec::new();
    let mut documents_needing_confirmation: Vec<Uuid> = Vec::new();

    for doc in &documents {
        if is_deal_tape(&doc.filename) {
            info!("Analyzing CSV for field mapping: {}", doc.filename);

            // Parse CSV to analyze field mappings
            match crate::services::deal_tape_parser::DealTapeParser::parse(&doc.data, &doc.filename)
            {
                Ok(parsed_csv) => {
                    if !parsed_csv.sheets.is_empty() {
                        let sheet = &parsed_csv.sheets[0];
                        let headers = &sheet.headers;
                        let rows = &sheet.rows;

                        // Take first 5 rows as samples
                        let sample_rows: Vec<std::collections::HashMap<String, String>> =
                            rows.iter().take(5).cloned().collect();

                        // Check cache and generate AI suggestions
                        let mut cached_mappings = Vec::new();
                        let mut unknown_fields = Vec::new();

                        for header in headers {
                            // Try to get cached mapping, but gracefully handle errors
                            match state.field_mapper.get_cached_mapping(header).await {
                                Ok(Some(cached)) => {
                                    info!(
                                        "Found cached mapping for '{}': {}",
                                        header, cached.target_field
                                    );
                                    cached_mappings.push(
                                        crate::models::field_mapping::FieldMappingSuggestion {
                                            source_field: header.to_string(),
                                            target_field: cached.target_field,
                                            confidence: cached.confidence_score,
                                            explanation: format!(
                                                "Previously approved (used {} times)",
                                                cached.usage_count
                                            ),
                                            sample_values: sample_rows
                                                .iter()
                                                .filter_map(|r| r.get(header).cloned())
                                                .filter(|v| !v.is_empty())
                                                .take(3)
                                                .collect(),
                                            from_cache: true,
                                        },
                                    );
                                }
                                Ok(None) => {
                                    // No cache entry, will use AI
                                    unknown_fields.push(header.to_string());
                                }
                                Err(e) => {
                                    // Cache error (permissions, table doesn't exist, etc.)
                                    // Log warning but continue - AI will handle it
                                    warn!(
                                        "Failed to check cache for '{}': {} (will use AI instead)",
                                        header, e
                                    );
                                    unknown_fields.push(header.to_string());
                                }
                            }
                        }

                        // Generate AI suggestions for unknown fields
                        let mut suggested_mappings = Vec::new();
                        let mut uncertain_mappings = Vec::new();

                        if !unknown_fields.is_empty() {
                            info!(
                                "Generating AI suggestions for {} unknown fields in {}",
                                unknown_fields.len(),
                                doc.filename
                            );

                            match state
                                .field_mapper
                                .generate_suggestions(&unknown_fields, &sample_rows)
                                .await
                            {
                                Ok(ai_suggestions) => {
                                    for suggestion in ai_suggestions {
                                        if suggestion.confidence >= 0.7 {
                                            suggested_mappings.push(suggestion);
                                        } else {
                                            uncertain_mappings.push(suggestion);
                                        }
                                    }
                                }
                                Err(e) => {
                                    warn!(
                                        "Failed to generate AI suggestions for {}: {}",
                                        doc.filename, e
                                    );
                                }
                            }
                        }

                        // If there are any uncertain or suggested mappings, require confirmation
                        let needs_confirmation =
                            !suggested_mappings.is_empty() || !uncertain_mappings.is_empty();

                        if needs_confirmation {
                            info!("CSV {} requires field mapping confirmation", doc.filename);
                            documents_needing_confirmation.push(doc.id);

                            let suggestions = crate::models::document::CsvMappingSuggestions {
                                total_columns: headers.len(),
                                cached_mappings,
                                suggested_mappings,
                                uncertain_mappings,
                            };

                            responses.push(doc.to_response_with_mappings(
                                crate::models::document::DocumentStatus::PendingMappingConfirmation,
                                suggestions,
                            ));
                        } else {
                            info!("CSV {} has all fields mapped from cache", doc.filename);
                            responses.push(doc.to_response(DocumentStatus::Uploading));
                        }
                    } else {
                        warn!(
                            "CSV {} has no sheets, treating as normal upload",
                            doc.filename
                        );
                        responses.push(doc.to_response(DocumentStatus::Uploading));
                    }
                }
                Err(e) => {
                    warn!(
                        "Failed to parse CSV {}: {}, treating as normal upload",
                        doc.filename, e
                    );
                    responses.push(doc.to_response(DocumentStatus::Uploading));
                }
            }
        } else {
            // Non-CSV documents (PDFs, etc.) proceed normally
            responses.push(doc.to_response(DocumentStatus::Uploading));
        }
    }

    let batch_response = BatchUploadResponse::new(responses);

    // Prepare documents for batch processing
    // Upload CSVs needing confirmation to S3 and DB (but don't process them yet)
    // Process other documents immediately
    let mut batch_documents = Vec::new();
    let mut csv_upload_tasks = Vec::new();

    for doc_metadata in documents {
        let doc_id = doc_metadata.id;
        let s3_key = doc_metadata.s3_key.clone();
        let filename = doc_metadata.filename.clone();
        let size_bytes = doc_metadata.size_bytes;
        let content_type = doc_metadata.content_type.clone();
        let data_bytes = doc_metadata.data.clone();

        if documents_needing_confirmation.contains(&doc_id) {
            // CSV needs confirmation: Upload to S3 and create DB record, but don't process yet
            info!(
                "Uploading CSV {} to S3 (pending mapping confirmation)",
                filename
            );

            let state_clone = state.clone();
            let user_id_clone = user_id.clone();
            let user_email_clone = user_email.clone();
            csv_upload_tasks.push(tokio::spawn(async move {
                // Upload to S3
                match state_clone
                    .s3_service
                    .upload_file(&s3_key, Bytes::from(data_bytes), &content_type)
                    .await
                {
                    Ok(_) => {
                        info!("Successfully uploaded CSV to S3: {}", doc_id);
                    }
                    Err(e) => {
                        error!("S3 upload failed for CSV {}: {}", doc_id, e);
                    }
                }

                // Generate presigned URL
                let s3_url = state_clone
                    .s3_service
                    .get_presigned_url(&s3_key, 7 * 24 * 3600)
                    .await
                    .unwrap_or_else(|e| {
                        warn!("Failed to generate presigned URL: {}", e);
                        state_clone.s3_service.get_object_url(&s3_key)
                    });

                // Create document record with pending_mapping_confirmation status
                match state_clone
                    .document_db
                    .create_document(
                        doc_id,
                        user_id_clone,
                        user_email_clone,
                        None, // company_id is optional for now
                        CreateDocumentParams {
                            s3_key: s3_key.clone(),
                            s3_url: s3_url.clone(),
                            filename: filename.clone(),
                            size_bytes,
                            content_type: content_type.clone(),
                            document_type: None, // Document type will be inferred
                        },
                    )
                    .await
                {
                    Ok(_) => {
                        info!(
                            "Created pending CSV document record in database: {}",
                            doc_id
                        );

                        // Update status to pending_mapping_confirmation
                        if let Err(e) = state_clone
                            .document_db
                            .update_status(
                                &doc_id,
                                crate::models::pipeline::PipelineStatus::Uploaded,
                            )
                            .await
                        {
                            error!("Failed to update CSV document status: {}", e);
                        }
                    }
                    Err(e) => {
                        error!("Failed to create CSV document record: {}", e);
                    }
                }
            }));
        } else {
            // Non-CSV or CSV with all fields cached: process immediately
            batch_documents.push((
                doc_id,
                s3_key,
                filename,
                size_bytes,
                content_type,
                data_bytes,
            ));
        }
    }

    // Wait for CSV uploads to complete
    if !csv_upload_tasks.is_empty() {
        info!(
            "Waiting for {} CSV uploads to S3...",
            csv_upload_tasks.len()
        );
        futures::future::join_all(csv_upload_tasks).await;
        info!("All CSV uploads completed");
    }

    // Spawn background task for batch processing (only for documents ready to process)
    if !batch_documents.is_empty() {
        let state_clone = state.clone();
        let user_id_clone = user_id.clone();
        let user_email_clone = user_email.clone();
        tokio::spawn(async move {
            info!(
                "Starting background batch processing for {} documents",
                batch_documents.len()
            );

            // Parallelize S3 uploads and database operations
            let upload_tasks: Vec<_> = batch_documents
                .into_iter()
                .map(
                    |(doc_id, s3_key, filename, size_bytes, content_type, data_bytes)| {
                        let state = state_clone.clone();
                        let uid = user_id_clone.clone();
                        let uemail = user_email_clone.clone();
                        let user_id_for_doc = user_id_clone.clone();
                        async move {
                            // Upload to S3 (parallel)
                            let s3_uploaded = match state
                                .s3_service
                                .upload_file(
                                    &s3_key,
                                    Bytes::from(data_bytes.clone()),
                                    &content_type,
                                )
                                .await
                            {
                                Ok(_) => {
                                    info!("Successfully uploaded document to S3: {}", doc_id);
                                    true
                                }
                                Err(e) => {
                                    warn!(
                                        "S3 upload failed for {} (continuing anyway): {}",
                                        doc_id, e
                                    );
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
                                    uid,
                                    uemail,
                                    None, // company_id is optional for now
                                    CreateDocumentParams {
                                        s3_key: s3_key.clone(),
                                        s3_url: s3_url.clone(),
                                        filename: filename.clone(),
                                        size_bytes,
                                        content_type: content_type.clone(),
                                        document_type: None, // Document type will be inferred during extraction
                                    },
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

                            // Return BatchDocument for pipeline processing
                            BatchDocument {
                                document_id: doc_id,
                                file_bytes: data_bytes,
                                document_type: None, // Document type will be inferred during extraction
                                filename,
                                user_id: user_id_for_doc,
                            }
                        }
                    },
                )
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
    } else {
        info!(
            "No documents to process in background (all require confirmation or failed validation)"
        );
    }

    // Return immediately with 200 status
    Ok((StatusCode::OK, Json(batch_response)))
}

// Helper struct for OpenAPI documentation
#[derive(serde::Deserialize, utoipa::ToSchema)]
struct MultipartFormData {
    /// The document file to upload
    #[schema(format = "binary")]
    #[allow(dead_code)]
    file: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_deal_tape() {
        // Test CSV files
        assert!(is_deal_tape("test.csv"));
        assert!(is_deal_tape("data.CSV"));

        // Test Excel files
        assert!(is_deal_tape("workbook.xlsx"));
        assert!(is_deal_tape("legacy.xls"));
        assert!(is_deal_tape("REPORT.XLSX"));

        // Test non-deal tape files
        assert!(!is_deal_tape("document.pdf"));
        assert!(!is_deal_tape("image.png"));
        assert!(!is_deal_tape("text.txt"));
        assert!(!is_deal_tape("no_extension"));

        // Test edge cases
        assert!(!is_deal_tape(""));
        assert!(is_deal_tape(".csv")); // Just extension - still valid
        assert!(is_deal_tape("file.with.dots.csv"));
    }

    #[test]
    fn test_max_file_size_constant() {
        assert_eq!(MAX_FILE_SIZE, 1024 * 1024 * 1024); // 1GB
    }
}
