use crate::{
    config::SurrealDbConfig,
    error::AppError,
    models::{
        embedding::EmbeddingChunk,
        extraction::ExtractionResult,
        pipeline::{OcrMetadata, OcrResult, PipelineStatus},
    },
};

/// Parameters for creating a new document
pub struct CreateDocumentParams {
    pub id: String,
    pub s3_key: String,
    pub s3_url: String,
    pub filename: String,
    pub size_bytes: u64,
    pub content_type: String,
    pub document_type: Option<String>,
}
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::{engine::any::Any, opt::auth::Root, Surreal};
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
    /// Document UUID (skip during deserialization as SurrealDB returns it as a Thing)
    #[serde(skip_deserializing)]
    pub id: String,

    /// S3 key where document is stored
    pub s3_key: String,

    /// Full S3 URL for accessing the document
    pub s3_url: String,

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

    /// Deal tape data (if this is a deal tape document)
    pub deal_tape_data: Option<serde_json::Value>,

    /// Deal extraction results (if deal extraction complete)
    pub deal_extraction: Option<serde_json::Value>,

    /// Loan tape ID (if deal was confirmed and created)
    pub loan_tape_id: Option<String>,

    /// Detailed processing progress information
    pub progress: Option<serde_json::Value>,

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
        info!(
            "Connecting to SurrealDB documents database at {}",
            config.url
        );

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
            db.signin(Root { username, password }).await.map_err(|e| {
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

    /// Get a clone of the database client
    pub fn get_db_client(&self) -> Surreal<Any> {
        self.db.clone()
    }

    /// Create a new document record
    pub async fn create_document(&self, params: CreateDocumentParams) -> Result<(), AppError> {
        let now = Utc::now();

        info!("Creating document record in database: {}", params.id);
        info!("S3 URL: {}", params.s3_url);

        // Create as JSON object - json! macro handles enum serialization correctly
        let record_json = serde_json::json!({
            "s3_key": params.s3_key,
            "s3_url": params.s3_url,
            "filename": params.filename,
            "status": "uploaded",  // Store as string directly
            "size_bytes": params.size_bytes,
            "content_type": params.content_type,
            "document_type": params.document_type,
            "ocr_text": null,
            "ocr_metadata": null,
            "extraction_results": null,
            "error_message": null,
            "retry_count": 0,
            "created_at": now.to_rfc3339(),
            "updated_at": now.to_rfc3339(),
        });

        // Use direct query to avoid deserialization issues
        self.db
            .query("CREATE type::thing('documents', $id) CONTENT $data")
            .bind(("id", params.id))
            .bind(("data", record_json))
            .await
            .map_err(|e| {
                error!("Failed to create document record: {}", e);
                AppError::InternalError(format!("Database insert failed: {}", e))
            })?;

        Ok(())
    }

    /// Update document status
    pub async fn update_status(&self, id: &Uuid, status: PipelineStatus) -> Result<(), AppError> {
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
            PipelineStatus::PendingUserReview => "pending_user_review",
            PipelineStatus::Inserting => "inserting",
            PipelineStatus::Complete => "complete",
            PipelineStatus::Failed => "failed",
        };

        // Use direct query to avoid deserialization issues
        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { status: $status, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("status", status_str))
            .bind(("updated_at", Utc::now().to_rfc3339()))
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

        // Use direct query to avoid deserialization issues
        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { status: 'ocr_complete', ocr_text: $text, ocr_metadata: $metadata, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("text", ocr_result.text))
            .bind(("metadata", serde_json::to_value(ocr_result.metadata).unwrap_or(serde_json::Value::Null)))
            .bind(("updated_at", Utc::now().to_rfc3339()))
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

        // Use direct query to avoid deserialization issues
        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { extraction_results: $results, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("results", serde_json::to_value(extraction_results).unwrap_or(serde_json::Value::Null)))
            .bind(("updated_at", Utc::now().to_rfc3339()))
            .await
            .map_err(|e| {
                error!("Failed to store extraction results: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(())
    }

    /// Store deal tape data (raw JSON)
    pub async fn store_deal_tape_data(
        &self,
        id: &Uuid,
        deal_tape_data: serde_json::Value,
    ) -> Result<(), AppError> {
        info!("Storing deal tape data for document {}", id);

        // Store the raw deal tape JSON
        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { deal_tape_data: $data, status: 'complete', updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("data", deal_tape_data))
            .bind(("updated_at", Utc::now().to_rfc3339()))
            .await
            .map_err(|e| {
                error!("Failed to store deal tape data: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        info!("Successfully stored deal tape data for document {}", id);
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
            PipelineStatus::PendingUserReview => "pending_user_review",
            PipelineStatus::Inserting => "inserting",
            PipelineStatus::Complete => "complete",
            PipelineStatus::Failed => "failed",
        };

        // Use direct query to avoid deserialization issues
        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { status: $status, error_message: $error, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("status", status_str))
            .bind(("error", error_message))
            .bind(("updated_at", Utc::now().to_rfc3339()))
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

        // Get current retry count using a query
        let mut result = self
            .db
            .query("SELECT retry_count FROM type::thing('documents', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to get document record: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let records: Vec<serde_json::Value> = result.take(0).unwrap_or_default();
        let current_count: u32 = records
            .first()
            .and_then(|r| r.get("retry_count"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;

        let new_count = current_count + 1;

        // Update with new count
        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { retry_count: $count, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("count", new_count))
            .bind(("updated_at", Utc::now().to_rfc3339()))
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

        let mut record: Option<DocumentRecord> = self
            .db
            .select(("documents", id.to_string().as_str()))
            .await
            .map_err(|e| {
                error!("Failed to get document record: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        // Manually set the id since we skip it during deserialization
        if let Some(ref mut r) = record {
            r.id = id.to_string();
        }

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
            PipelineStatus::PendingUserReview => "pending_user_review",
            PipelineStatus::Inserting => "inserting",
            PipelineStatus::Complete => "complete",
            PipelineStatus::Failed => "failed",
        };

        // Query and get results using string conversion for id
        // Explicitly select fields to avoid enum serialization issues
        // Cast meta::id(id) to string to avoid enum serialization issues
        let mut result = self
            .db
            .query(
                "SELECT
                <string>meta::id(id) as doc_id,
                s3_key, s3_url, filename, status, size_bytes, content_type,
                ocr_text, ocr_metadata, extraction_results,
                deal_tape_data, deal_extraction, loan_tape_id, progress,
                error_message, retry_count, created_at, updated_at
            FROM documents WHERE status = $status",
            )
            .bind(("status", status_str))
            .await
            .map_err(|e| {
                error!("Failed to query documents: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        // Deserialize directly to DocumentRecord
        #[derive(Debug, serde::Deserialize)]
        struct QueryRecord {
            doc_id: String,
            s3_key: String,
            s3_url: Option<String>, // Can be null for old records
            filename: String,
            status: String,
            size_bytes: u64,
            content_type: String,
            ocr_text: Option<String>,
            ocr_metadata: Option<OcrMetadata>,
            extraction_results: Option<Vec<ExtractionResult>>,
            deal_tape_data: Option<serde_json::Value>,
            deal_extraction: Option<serde_json::Value>,
            loan_tape_id: Option<String>,
            progress: Option<serde_json::Value>,
            error_message: Option<String>,
            retry_count: u32,
            created_at: DateTime<Utc>,
            updated_at: DateTime<Utc>,
        }

        // First, try to get the raw JSON to debug
        let raw_json: Vec<serde_json::Value> = result.take(0).map_err(|e| {
            error!("Failed to take query results: {}", e);
            AppError::InternalError(format!("Database result parsing failed: {}", e))
        })?;

        debug!("Query returned {} results", raw_json.len());
        if !raw_json.is_empty() {
            debug!(
                "First result keys: {:?}",
                raw_json[0]
                    .as_object()
                    .map(|o| o.keys().collect::<Vec<_>>())
            );
        }

        // Convert to QueryRecord
        let query_records: Vec<QueryRecord> = raw_json
            .into_iter()
            .map(|v| {
                serde_json::from_value(v.clone()).map_err(|e| {
                    error!("Failed to deserialize record: {}", e);
                    error!(
                        "Problematic record: {}",
                        serde_json::to_string_pretty(&v).unwrap_or_default()
                    );
                    AppError::InternalError(format!("Failed to deserialize: {}", e))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        // Convert to DocumentRecord
        let documents: Vec<DocumentRecord> = query_records
            .into_iter()
            .map(|r| DocumentRecord {
                id: r.doc_id,
                s3_key: r.s3_key.clone(),
                // Generate presigned URL if missing (for old records)
                s3_url: r
                    .s3_url
                    .unwrap_or_else(|| format!("s3://{}/{}", "arda-idr-local", r.s3_key)),
                filename: r.filename,
                status: r.status,
                size_bytes: r.size_bytes,
                content_type: r.content_type,
                ocr_text: r.ocr_text,
                ocr_metadata: r.ocr_metadata,
                extraction_results: r.extraction_results,
                deal_tape_data: r.deal_tape_data,
                deal_extraction: r.deal_extraction,
                loan_tape_id: r.loan_tape_id,
                progress: r.progress,
                error_message: r.error_message,
                retry_count: r.retry_count,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect();

        Ok(documents)
    }

    /// Store embeddings for a document
    ///
    /// Stores embedding chunks in the `documents_embeddings` table.
    /// Each chunk includes the text, vector, and metadata.
    pub async fn store_embeddings(&self, chunks: Vec<EmbeddingChunk>) -> Result<(), AppError> {
        if chunks.is_empty() {
            info!("No embeddings to store");
            return Ok(());
        }

        let document_id = chunks[0].document_id.clone();
        let chunks_count = chunks.len();

        info!(
            "Storing {} embedding chunks for document {}",
            chunks_count, document_id
        );

        // Store each chunk in the documents_embeddings table
        for chunk in chunks {
            let chunk_json = serde_json::to_value(&chunk).map_err(|e| {
                error!("Failed to serialize embedding chunk: {}", e);
                AppError::InternalError(format!("Chunk serialization failed: {}", e))
            })?;

            // Create record with the chunk's UUID as the ID
            self.db
                .query("CREATE type::thing('documents_embeddings', $id) CONTENT $data")
                .bind(("id", chunk.id.clone()))
                .bind(("data", chunk_json))
                .await
                .map_err(|e| {
                    error!("Failed to store embedding chunk: {}", e);
                    AppError::InternalError(format!("Embedding storage failed: {}", e))
                })?;

            debug!(
                "Stored embedding chunk {} (index {})",
                chunk.id, chunk.chunk_index
            );
        }

        info!(
            "Successfully stored {} embedding chunks for document {}",
            chunks_count, document_id
        );

        Ok(())
    }

    /// Retrieve all embeddings for a document
    ///
    /// Returns all embedding chunks for a given document ID, ordered by chunk_index.
    #[allow(dead_code)]
    pub async fn get_embeddings(&self, document_id: &str) -> Result<Vec<EmbeddingChunk>, AppError> {
        debug!("Retrieving embeddings for document {}", document_id);

        let doc_id_owned = document_id.to_string();

        let mut result = self
            .db
            .query("SELECT * FROM documents_embeddings WHERE document_id = $doc_id ORDER BY chunk_index ASC")
            .bind(("doc_id", doc_id_owned))
            .await
            .map_err(|e| {
                error!("Failed to query embeddings: {}", e);
                AppError::InternalError(format!("Embedding query failed: {}", e))
            })?;

        let chunks: Vec<EmbeddingChunk> = result.take(0).map_err(|e| {
            error!("Failed to parse embedding results: {}", e);
            AppError::InternalError(format!("Embedding parsing failed: {}", e))
        })?;

        info!(
            "Retrieved {} embedding chunks for document {}",
            chunks.len(),
            document_id
        );

        Ok(chunks)
    }

    /// Delete all embeddings for a document
    ///
    /// Removes all embedding chunks associated with a document ID.
    #[allow(dead_code)]
    pub async fn delete_embeddings(&self, document_id: &str) -> Result<usize, AppError> {
        info!("Deleting embeddings for document {}", document_id);

        let doc_id_owned = document_id.to_string();

        let mut result = self
            .db
            .query("DELETE documents_embeddings WHERE document_id = $doc_id RETURN BEFORE")
            .bind(("doc_id", doc_id_owned))
            .await
            .map_err(|e| {
                error!("Failed to delete embeddings: {}", e);
                AppError::InternalError(format!("Embedding deletion failed: {}", e))
            })?;

        let deleted: Vec<EmbeddingChunk> = result.take(0).unwrap_or_default();
        let count = deleted.len();

        info!(
            "Deleted {} embedding chunks for document {}",
            count, document_id
        );

        Ok(count)
    }

    /// Store deal extraction results
    pub async fn store_deal_extraction(
        &self,
        id: &Uuid,
        deal_extraction: serde_json::Value,
    ) -> Result<(), AppError> {
        info!("Storing deal extraction for document {}", id);

        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { deal_extraction: $extraction, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("extraction", deal_extraction))
            .bind(("updated_at", Utc::now().to_rfc3339()))
            .await
            .map_err(|e| {
                error!("Failed to store deal extraction: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        info!("Successfully stored deal extraction for document {}", id);
        Ok(())
    }

    /// Update loan tape ID for a document after deal confirmation
    pub async fn update_loan_tape_id(
        &self,
        id: &Uuid,
        loan_tape_id: &Uuid,
    ) -> Result<(), AppError> {
        info!(
            "Updating loan_tape_id for document {}: {}",
            id, loan_tape_id
        );

        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { loan_tape_id: $loan_tape_id, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("loan_tape_id", loan_tape_id.to_string()))
            .bind(("updated_at", Utc::now().to_rfc3339()))
            .await
            .map_err(|e| {
                error!("Failed to update loan_tape_id: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        info!("Successfully updated loan_tape_id for document {}", id);
        Ok(())
    }

    /// Get extraction results for a document
    #[allow(dead_code)]
    pub async fn get_extraction(&self, id: &Uuid) -> Result<Option<serde_json::Value>, AppError> {
        debug!("Getting extraction results for document {}", id);

        let query = "SELECT extraction_results FROM type::thing('documents', $id)";
        let mut result = self
            .db
            .query(query)
            .bind(("id", id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to query extraction: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        #[derive(Deserialize)]
        struct ExtractionQuery {
            extraction_results: Option<serde_json::Value>,
        }

        let extraction: Option<ExtractionQuery> = result.take(0).map_err(|e| {
            error!("Failed to parse extraction query result: {}", e);
            AppError::InternalError(format!("Failed to parse result: {}", e))
        })?;

        Ok(extraction.and_then(|e| e.extraction_results))
    }

    /// Update processing progress for a document
    pub async fn update_progress(
        &self,
        id: &Uuid,
        progress: &crate::models::progress::ProcessingProgress,
    ) -> Result<(), AppError> {
        debug!(
            "Updating progress for document {}: {}%",
            id, progress.progress_percentage
        );

        let progress_json = serde_json::to_value(progress).map_err(|e| {
            error!("Failed to serialize progress: {}", e);
            AppError::InternalError(format!("Failed to serialize progress: {}", e))
        })?;

        self.db
            .query("UPDATE type::thing('documents', $id) MERGE { progress: $progress, updated_at: $updated_at }")
            .bind(("id", id.to_string()))
            .bind(("progress", progress_json))
            .bind(("updated_at", Utc::now().to_rfc3339()))
            .await
            .map_err(|e| {
                error!("Failed to update progress: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        Ok(())
    }
}
