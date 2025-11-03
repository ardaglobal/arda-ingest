use axum::{
    extract::{Multipart, State},
    http::StatusCode,
    Json,
};
use bytes::Bytes;
use tracing::{error, info, warn};

use crate::{
    error::AppError,
    models::document::{DocumentMetadata, DocumentResponse, DocumentStatus},
    services::s3::S3Service,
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
    State(s3_service): State<S3Service>,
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
    let file_data = file_data.ok_or_else(|| AppError::InvalidFile("No file provided".to_string()))?;
    let filename = filename.ok_or_else(|| AppError::InvalidFile("No filename provided".to_string()))?;
    let content_type =
        content_type.ok_or_else(|| AppError::InvalidFile("No content type provided".to_string()))?;

    // Create document metadata
    let doc_metadata = DocumentMetadata::new(filename, content_type, file_data);

    info!(
        "Document accepted: id={}, filename={}, size={} bytes",
        doc_metadata.id, doc_metadata.filename, doc_metadata.size_bytes
    );

    // Prepare response immediately
    let response = doc_metadata.to_response(DocumentStatus::Uploading);

    // Spawn background task for S3 upload
    let s3_key = doc_metadata.s3_key.clone();
    let content_type_clone = doc_metadata.content_type.clone();
    let data_bytes = Bytes::from(doc_metadata.data);

    tokio::spawn(async move {
        info!("Starting background S3 upload for document: {}", response.id);

        match s3_service
            .upload_file(&s3_key, data_bytes, &content_type_clone)
            .await
        {
            Ok(_) => {
                info!("Successfully uploaded document to S3: {}", response.id);
                // TODO: Update document status in database to "Uploaded"
            }
            Err(e) => {
                error!("Failed to upload document to S3: {}", e);
                // TODO: Update document status in database to "Failed"
            }
        }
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
}
