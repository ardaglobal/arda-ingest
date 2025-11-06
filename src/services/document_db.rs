use crate::{
    config::SurrealDbConfig,
    error::AppError,
    models::{
        extraction::ExtractionResult,
        pipeline::{OcrMetadata, OcrResult, PipelineStatus},
    },
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::{
    engine::any::Any,
    opt::auth::Root,
    Surreal,
};
use tracing::{debug, error, info};
use uuid::Uuid;

/// SurrealDB service for tracking document processing status
///
/// Stores documents in the `arda_documents` database to track
/// pipeline progress, OCR results, and error states.
#[derive(Clone)]
pub struct DocumentDbService {
    db: Surreal<Any>,
}

/// Document record stored in SurrealDB
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentRecord {
    /// Document UUID
    pub id: String,

    /// S3 key where document is stored
    pub s3_key: String,

    /// Original filename
    pub filename: String,

    /// Current pipeline status (stored as string in DB)
    pub status: String,

    /// File size in bytes
    pub size_bytes: u64,

    /// MIME content type
    pub content_type: String,

    /// Extracted OCR text (if OCR complete)
    pub ocr_text: Option<String>,

    /// OCR metadata (if OCR complete)
    pub ocr_metadata: Option<OcrMetadata>,

    /// Extraction results (if extraction complete)
    pub extraction_results: Option<Vec<ExtractionResult>>,

    /// Error message if processing failed
    pub error_message: Option<String>,

    /// Number of retry attempts
    pub retry_count: u32,

    /// When document was uploaded
    pub created_at: DateTime<Utc>,

    /// Last status update time
    pub updated_at: DateTime<Utc>,
}

impl DocumentDbService {
    /// Create a new document database service
    pub async fn new(config: SurrealDbConfig) -> Result<Self, AppError> {
        info!("Connecting to SurrealDB documents database at {}", config.url);

        // Connect to SurrealDB using engine::any for flexible connection strings
        let db = surrealdb::engine::any::connect(&config.url)
            .await
            .map_err(|e| {
                error!("Failed to connect to SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB connection failed: {}", e))
            })?;

        // Select namespace and database
        db.use_ns(&config.namespace)
            .use_db(&config.database)
            .await
            .map_err(|e| {
                error!("Failed to use namespace/database: {}", e);
                AppError::InternalError(format!("SurrealDB namespace/database error: {}", e))
            })?;

        // Authenticate if credentials provided
        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            db.signin(Root {
                username,
                password,
            })
            .await
            .map_err(|e| {
                error!("Failed to authenticate with SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB authentication failed: {}", e))
            })?;

            info!(
                "Authenticated and connected to SurrealDB: namespace={}, database={}",
                config.namespace, config.database
            );
        } else {
            info!(
                "Connected to SurrealDB (no auth): namespace={}, database={}",
                config.namespace, config.database
            );
        }

        Ok(Self { db })
    }

    /// Create a new document record
    pub async fn create_document(
        &self,
        id: Uuid,
        s3_key: String,
        filename: String,
        size_bytes: u64,
        content_type: String,
        document_type: Option<String>,
    ) -> Result<(), AppError> {
        let now = Utc::now();

        info!("Creating document record in database: {}", id);

        // Create as JSON object - json! macro handles enum serialization correctly
        let record_json = serde_json::json!({
            "id": id.to_string(),
            "s3_key": s3_key,
            "filename": filename,
            "status": "uploaded",  // Store as string directly
            "size_bytes": size_bytes,
            "content_type": content_type,
            "document_type": document_type,
            "ocr_text": null,
            "ocr_metadata": null,
            "extraction_results": null,
            "error_message": null,
            "retry_count": 0,
            "created_at": now,
            "updated_at": now,
        });

        // Use serde_json::Value to avoid deserialization issues with SurrealDB Thing type
        self.db
            .create::<Option<serde_json::Value>>(("documents", id.to_string().as_str()))
            .content(record_json)
            .await
            .map_err(|e| {
                error!("Failed to create document record: {}", e);
                AppError::InternalError(format!("Database insert failed: {}", e))
            })?;

        Ok(())
    }

    /// Update document status
    pub async fn update_status(
        &self,
        id: &Uuid,
        status: PipelineStatus,
    ) -> Result<(), AppError> {
        debug!("Updating document {} status to {:?}", id, status);

        // Convert enum to string representation for storage
        let status_str = match status {
            PipelineStatus::Uploaded => "uploaded",
            PipelineStatus::OcrProcessing => "ocr_processing",
            PipelineStatus::OcrComplete => "ocr_complete",
            PipelineStatus::OcrFailed => "ocr_failed",
            PipelineStatus::Sectioning => "sectioning",
            PipelineStatus::Extracting => "extracting",
            PipelineStatus::Validating => "validating",
            PipelineStatus::Inserting => "inserting",
            PipelineStatus::Complete => "complete",
            PipelineStatus::Failed => "failed",
        };

        // Use serde_json::Value to avoid deserialization issues with SurrealDB Thing type
        self.db
            .update::<Option<serde_json::Value>>(("documents", id.to_string().as_str()))
            .merge(serde_json::json!({
                "status": status_str,
                "updated_at": Utc::now()
            }))
            .await
            .map_err(|e| {
                error!("Failed to update document status: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(())
    }

    /// Store OCR results
    pub async fn store_ocr_results(
        &self,
        id: &Uuid,
        ocr_result: OcrResult,
    ) -> Result<(), AppError> {
        info!("Storing OCR results for document {}", id);

        // Use serde_json::Value to avoid deserialization issues with SurrealDB Thing type
        self.db
            .update::<Option<serde_json::Value>>(("documents", id.to_string().as_str()))
            .merge(serde_json::json!({
                "status": "ocr_complete",
                "ocr_text": ocr_result.text,
                "ocr_metadata": ocr_result.metadata,
                "updated_at": Utc::now()
            }))
            .await
            .map_err(|e| {
                error!("Failed to store OCR results: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(())
    }

    /// Store extraction results
    pub async fn store_extraction_results(
        &self,
        id: &Uuid,
        extraction_results: Vec<ExtractionResult>,
    ) -> Result<(), AppError> {
        info!("Storing extraction results for document {}", id);

        // Use serde_json::Value to avoid deserialization issues with SurrealDB Thing type
        self.db
            .update::<Option<serde_json::Value>>(("documents", id.to_string().as_str()))
            .merge(serde_json::json!({
                "extraction_results": extraction_results,
                "updated_at": Utc::now()
            }))
            .await
            .map_err(|e| {
                error!("Failed to store extraction results: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(())
    }

    /// Record an error and update status to failed
    pub async fn record_error(
        &self,
        id: &Uuid,
        error_message: String,
        status: PipelineStatus,
    ) -> Result<(), AppError> {
        error!("Recording error for document {}: {}", id, error_message);

        // Convert enum to string representation for storage
        let status_str = match status {
            PipelineStatus::Uploaded => "uploaded",
            PipelineStatus::OcrProcessing => "ocr_processing",
            PipelineStatus::OcrComplete => "ocr_complete",
            PipelineStatus::OcrFailed => "ocr_failed",
            PipelineStatus::Sectioning => "sectioning",
            PipelineStatus::Extracting => "extracting",
            PipelineStatus::Validating => "validating",
            PipelineStatus::Inserting => "inserting",
            PipelineStatus::Complete => "complete",
            PipelineStatus::Failed => "failed",
        };

        // Use serde_json::Value to avoid deserialization issues with SurrealDB Thing type
        self.db
            .update::<Option<serde_json::Value>>(("documents", id.to_string().as_str()))
            .merge(serde_json::json!({
                "status": status_str,
                "error_message": error_message,
                "updated_at": Utc::now()
            }))
            .await
            .map_err(|e| {
                error!("Failed to record error: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(())
    }

    /// Increment retry count
    pub async fn increment_retry_count(&self, id: &Uuid) -> Result<u32, AppError> {
        debug!("Incrementing retry count for document {}", id);

        // Get current record
        let record: Option<DocumentRecord> = self
            .db
            .select(("documents", id.to_string().as_str()))
            .await
            .map_err(|e| {
                error!("Failed to get document record: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let new_count = record.map(|r| r.retry_count + 1).unwrap_or(1);

        // Use serde_json::Value to avoid deserialization issues with SurrealDB Thing type
        self.db
            .update::<Option<serde_json::Value>>(("documents", id.to_string().as_str()))
            .merge(serde_json::json!({
                "retry_count": new_count,
                "updated_at": Utc::now()
            }))
            .await
            .map_err(|e| {
                error!("Failed to increment retry count: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(new_count)
    }

    /// Get a document record by ID
    pub async fn get_document(&self, id: &Uuid) -> Result<Option<DocumentRecord>, AppError> {
        debug!("Retrieving document record: {}", id);

        let record: Option<DocumentRecord> = self
            .db
            .select(("documents", id.to_string().as_str()))
            .await
            .map_err(|e| {
                error!("Failed to get document record: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        Ok(record)
    }

    /// Get all documents with a specific status
    pub async fn get_documents_by_status(
        &self,
        status: PipelineStatus,
    ) -> Result<Vec<DocumentRecord>, AppError> {
        debug!("Querying documents with status: {:?}", status);

        // Convert enum to string representation for query
        let status_str = match status {
            PipelineStatus::Uploaded => "uploaded",
            PipelineStatus::OcrProcessing => "ocr_processing",
            PipelineStatus::OcrComplete => "ocr_complete",
            PipelineStatus::OcrFailed => "ocr_failed",
            PipelineStatus::Sectioning => "sectioning",
            PipelineStatus::Extracting => "extracting",
            PipelineStatus::Validating => "validating",
            PipelineStatus::Inserting => "inserting",
            PipelineStatus::Complete => "complete",
            PipelineStatus::Failed => "failed",
        };

        let mut result = self
            .db
            .query("SELECT * FROM documents WHERE status = $status")
            .bind(("status", status_str))
            .await
            .map_err(|e| {
                error!("Failed to query documents: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let documents: Vec<DocumentRecord> = result.take(0).map_err(|e| {
            error!("Failed to parse query results: {}", e);
            AppError::InternalError(format!("Database result parsing failed: {}", e))
        })?;

        Ok(documents)
    }
}
