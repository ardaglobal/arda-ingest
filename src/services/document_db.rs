use crate::{
    config::SurrealDbConfig,
    error::AppError,
    models::{
        correlation::{AssociationStatus, DocumentLoanTapeAssociation, ListAssociationsQuery},
        covenant::CovenantType,
        covenant_query::CovenantQuery,
        embedding::EmbeddingChunk,
        extraction::ExtractionResult,
        loan_tape::{CorrelationStatus, ListLoanTapeEntriesQuery, LoanTapeEntry},
        pipeline::{OcrMetadata, OcrResult, PipelineStatus},
    },
    services::covenant_matcher::CovenantMatcher,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::{engine::any::Any, opt::auth::Root, Surreal};
use tracing::{debug, error, info, warn};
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

    /// User who uploaded the document
    pub user_id: String,

    /// User email for filtering and display
    pub user_email: String,

    /// Company/tenant ID (optional for future multi-tenant support)
    pub company_id: Option<Uuid>,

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

    /// Source loan tape document ID (for correlation matching)
    /// This references the CSV/Excel document that contains the loan tape entries
    /// that this document should be matched against
    pub source_loan_tape_document_id: Option<String>,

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

/// Parameters for creating a new document
pub struct CreateDocumentParams {
    pub id: Uuid,
    pub user_id: String,
    pub user_email: String,
    pub company_id: Option<Uuid>,
    pub s3_key: String,
    pub s3_url: String,
    pub filename: String,
    pub size_bytes: u64,
    pub content_type: String,
    pub document_type: Option<String>,
    pub source_loan_tape_document_id: Option<String>,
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
        let CreateDocumentParams {
            id,
            user_id,
            user_email,
            company_id,
            s3_key,
            s3_url,
            filename,
            size_bytes,
            content_type,
            document_type,
            source_loan_tape_document_id,
        } = params;
        let now = Utc::now();

        info!("Creating document record in database: {}", id);
        info!("S3 URL: {}", s3_url);
        info!("Document uploaded by user: {} ({})", user_email, user_id);
        if let Some(ref loan_tape_id) = source_loan_tape_document_id {
            info!(
                "Document will be matched against loan tape: {}",
                loan_tape_id
            );
        }

        // Create as JSON object - json! macro handles enum serialization correctly
        let record_json = serde_json::json!({
            "user_id": user_id,
            "user_email": user_email,
            "company_id": company_id.map(|id| id.to_string()),
            "s3_key": s3_key,
            "s3_url": s3_url,
            "filename": filename,
            "status": "uploaded",  // Store as string directly
            "size_bytes": size_bytes,
            "content_type": content_type,
            "document_type": document_type,
            "ocr_text": null,
            "ocr_metadata": null,
            "extraction_results": null,
            "source_loan_tape_document_id": source_loan_tape_document_id,
            "error_message": null,
            "retry_count": 0,
            "created_at": now.to_rfc3339(),
            "updated_at": now.to_rfc3339(),
        });

        // Use direct query to avoid deserialization issues
        self.db
            .query("CREATE type::thing('documents', $id) CONTENT $data")
            .bind(("id", id.to_string()))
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

        // Use query with explicit field selection to handle backward compatibility
        let mut result = self
            .db
            .query(
                "SELECT
                <string>meta::id(id) as doc_id,
                user_id, user_email, company_id,
                s3_key, s3_url, filename, status, size_bytes, content_type,
                ocr_text, ocr_metadata, extraction_results,
                deal_tape_data, deal_extraction, loan_tape_id, progress,
                error_message, retry_count, created_at, updated_at
            FROM type::thing('documents', $id)",
            )
            .bind(("id", id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to get document record: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        #[derive(Debug, serde::Deserialize)]
        struct QueryRecord {
            doc_id: String,
            user_id: Option<String>,
            user_email: Option<String>,
            company_id: Option<String>,
            s3_key: String,
            s3_url: Option<String>,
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
            source_loan_tape_document_id: Option<String>,
            progress: Option<serde_json::Value>,
            error_message: Option<String>,
            retry_count: u32,
            created_at: DateTime<Utc>,
            updated_at: DateTime<Utc>,
        }

        let records: Vec<QueryRecord> = result.take(0).map_err(|e| {
            error!("Failed to parse document query result: {}", e);
            AppError::InternalError(format!("Failed to parse result: {}", e))
        })?;

        if records.is_empty() {
            return Ok(None);
        }

        let r = &records[0];

        // Skip documents without user_id - they should be cleaned up
        if r.user_id.is_none() || r.user_id.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
            warn!(
                "Document {} is missing user_id - skipping (will be cleaned up)",
                id
            );
            return Ok(None);
        }

        let record = DocumentRecord {
            id: r.doc_id.clone(),
            user_id: r.user_id.clone().unwrap_or_else(|| "unknown".to_string()),
            user_email: r
                .user_email
                .clone()
                .unwrap_or_else(|| "unknown@legacy".to_string()),
            company_id: r.company_id.as_ref().and_then(|s| Uuid::parse_str(s).ok()),
            s3_key: r.s3_key.clone(),
            s3_url: r
                .s3_url
                .clone()
                .unwrap_or_else(|| format!("s3://{}/{}", "arda-idr-local", r.s3_key)),
            filename: r.filename.clone(),
            status: r.status.clone(),
            size_bytes: r.size_bytes,
            content_type: r.content_type.clone(),
            ocr_text: r.ocr_text.clone(),
            ocr_metadata: r.ocr_metadata.clone(),
            extraction_results: r.extraction_results.clone(),
            deal_tape_data: r.deal_tape_data.clone(),
            deal_extraction: r.deal_extraction.clone(),
            loan_tape_id: r.loan_tape_id.clone(),
            source_loan_tape_document_id: r.source_loan_tape_document_id.clone(),
            progress: r.progress.clone(),
            error_message: r.error_message.clone(),
            retry_count: r.retry_count,
            created_at: r.created_at,
            updated_at: r.updated_at,
        };

        Ok(Some(record))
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
                user_id, user_email, company_id,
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
            user_id: Option<String>,    // Optional for backward compatibility
            user_email: Option<String>, // Optional for backward compatibility
            company_id: Option<String>, // Optional for backward compatibility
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
            source_loan_tape_document_id: Option<String>,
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

        // Convert to DocumentRecord, filtering out documents without user_id
        let documents: Vec<DocumentRecord> = query_records
            .into_iter()
            .filter(|r| {
                // Skip documents without user_id
                if r.user_id.is_none() || r.user_id.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
                    warn!(
                        "Skipping document {} - missing user_id (will be cleaned up)",
                        r.doc_id
                    );
                    false
                } else {
                    true
                }
            })
            .map(|r| DocumentRecord {
                id: r.doc_id,
                user_id: r.user_id.unwrap_or_else(|| "unknown".to_string()), // Default for old records
                user_email: r.user_email.unwrap_or_else(|| "unknown@legacy".to_string()), // Default for old records
                company_id: r.company_id.and_then(|s| Uuid::parse_str(&s).ok()),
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
                source_loan_tape_document_id: r.source_loan_tape_document_id,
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

    /// Delete all embeddings for a document
    ///
    /// Removes all embedding chunks associated with a document ID.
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

    /// Clear deal extraction data from a document
    pub async fn clear_deal_extraction(&self, id: &Uuid) -> Result<(), AppError> {
        info!("Clearing deal extraction for document {}", id);

        self.db
            .query(
                "UPDATE type::thing('documents', $id) MERGE {
                deal_extraction: NONE,
                loan_tape_id: NONE,
                updated_at: $updated_at
            }",
            )
            .bind(("id", id.to_string()))
            .bind(("updated_at", Utc::now().to_rfc3339()))
            .await
            .map_err(|e| {
                error!("Failed to clear deal extraction: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        info!("Successfully cleared deal extraction for document {}", id);
        Ok(())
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

    /// List documents with optional filters
    pub async fn list_documents(
        &self,
        user_id: Option<&str>,
        user_email: Option<&str>,
        status: Option<PipelineStatus>,
        limit: usize,
        offset: usize,
    ) -> Result<Vec<DocumentRecord>, AppError> {
        debug!("Listing documents with filters: user_id={:?}, user_email={:?}, status={:?}, limit={}, offset={}",
               user_id, user_email, status, limit, offset);

        // Build the WHERE clause dynamically
        let mut where_conditions = Vec::new();

        if user_id.is_some() {
            where_conditions.push("user_id = $user_id");
        }
        if user_email.is_some() {
            where_conditions.push("user_email = $user_email");
        }
        if status.is_some() {
            where_conditions.push("status = $status");
        }

        let where_clause = if where_conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", where_conditions.join(" AND "))
        };

        let query = format!(
            "SELECT
                <string>meta::id(id) as doc_id,
                user_id, user_email, company_id,
                s3_key, s3_url, filename, status, size_bytes, content_type,
                ocr_text, ocr_metadata, extraction_results,
                deal_tape_data, deal_extraction, loan_tape_id, progress,
                error_message, retry_count, created_at, updated_at
            FROM documents {} ORDER BY created_at DESC LIMIT $limit START $offset",
            where_clause
        );

        let mut query_builder = self.db.query(&query);

        if let Some(uid) = user_id {
            query_builder = query_builder.bind(("user_id", uid.to_string()));
        }
        if let Some(email) = user_email {
            query_builder = query_builder.bind(("user_email", email.to_string()));
        }
        if let Some(s) = status {
            let status_str = match s {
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
            query_builder = query_builder.bind(("status", status_str));
        }

        query_builder = query_builder
            .bind(("limit", limit))
            .bind(("offset", offset));

        let mut result = query_builder.await.map_err(|e| {
            error!("Failed to query documents: {}", e);
            AppError::InternalError(format!("Database query failed: {}", e))
        })?;

        #[derive(Debug, serde::Deserialize)]
        struct QueryRecord {
            doc_id: String,
            user_id: Option<String>,
            user_email: Option<String>,
            company_id: Option<String>,
            s3_key: String,
            s3_url: Option<String>,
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
            source_loan_tape_document_id: Option<String>,
            progress: Option<serde_json::Value>,
            error_message: Option<String>,
            retry_count: u32,
            created_at: DateTime<Utc>,
            updated_at: DateTime<Utc>,
        }

        let raw_json: Vec<serde_json::Value> = result.take(0).map_err(|e| {
            error!("Failed to take query results: {}", e);
            AppError::InternalError(format!("Database result parsing failed: {}", e))
        })?;

        let query_records: Vec<QueryRecord> = raw_json
            .into_iter()
            .map(|v| {
                serde_json::from_value(v.clone()).map_err(|e| {
                    error!("Failed to deserialize record: {}", e);
                    AppError::InternalError(format!("Failed to deserialize: {}", e))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let documents: Vec<DocumentRecord> = query_records
            .into_iter()
            .filter(|r| {
                // Skip documents without user_id
                if r.user_id.is_none() || r.user_id.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
                    warn!(
                        "Skipping document {} - missing user_id (will be cleaned up)",
                        r.doc_id
                    );
                    false
                } else {
                    true
                }
            })
            .map(|r| DocumentRecord {
                id: r.doc_id,
                user_id: r.user_id.unwrap_or_else(|| "unknown".to_string()),
                user_email: r.user_email.unwrap_or_else(|| "unknown@legacy".to_string()),
                company_id: r.company_id.and_then(|s| Uuid::parse_str(&s).ok()),
                s3_key: r.s3_key.clone(),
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
                source_loan_tape_document_id: r.source_loan_tape_document_id,
                progress: r.progress,
                error_message: r.error_message,
                retry_count: r.retry_count,
                created_at: r.created_at,
                updated_at: r.updated_at,
            })
            .collect();

        info!("Found {} documents matching filters", documents.len());
        Ok(documents)
    }

    /// Find documents without user_id (invalid/legacy documents)
    pub async fn find_documents_without_user_id(&self) -> Result<Vec<(String, String)>, AppError> {
        info!("Finding documents without user_id");

        let mut result = self
            .db
            .query("SELECT <string>meta::id(id) as doc_id, s3_key FROM documents WHERE user_id = NONE OR user_id IS NULL OR user_id = ''")
            .await
            .map_err(|e| {
                error!("Failed to query documents without user_id: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        #[derive(Debug, serde::Deserialize)]
        struct InvalidDoc {
            doc_id: String,
            s3_key: String,
        }

        let invalid_docs: Vec<InvalidDoc> = result.take(0).unwrap_or_default();

        let result: Vec<(String, String)> = invalid_docs
            .into_iter()
            .map(|doc| (doc.doc_id, doc.s3_key))
            .collect();

        info!("Found {} documents without user_id", result.len());
        Ok(result)
    }

    /// Delete a document record from the database
    pub async fn delete_document(&self, id: &Uuid) -> Result<(), AppError> {
        info!("Deleting document record: {}", id);

        self.db
            .query("DELETE type::thing('documents', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to delete document: {}", e);
                AppError::InternalError(format!("Database delete failed: {}", e))
            })?;

        info!("Successfully deleted document record: {}", id);
        Ok(())
    }

    // ========================================
    // Loan Tape Entry Methods
    // ========================================

    /// Create a loan tape entry in the database
    pub async fn create_loan_tape_entry(&self, entry: &LoanTapeEntry) -> Result<(), AppError> {
        debug!("Creating loan tape entry: {}", entry.id);

        let entry_json = serde_json::to_value(entry).map_err(|e| {
            error!("Failed to serialize loan tape entry: {}", e);
            AppError::InternalError(format!("Failed to serialize loan tape entry: {}", e))
        })?;

        self.db
            .query("CREATE type::thing('loan_tape_entries', $id) CONTENT $entry")
            .bind(("id", entry.id.to_string()))
            .bind(("entry", entry_json))
            .await
            .map_err(|e| {
                error!("Failed to create loan tape entry: {}", e);
                AppError::InternalError(format!("Database insert failed: {}", e))
            })?;

        info!("Created loan tape entry: {}", entry.id);
        Ok(())
    }

    /// Get a loan tape entry by ID
    pub async fn get_loan_tape_entry(&self, id: &Uuid) -> Result<Option<LoanTapeEntry>, AppError> {
        debug!("Fetching loan tape entry: {}", id);

        let mut result = self
            .db
            .query("SELECT * FROM type::thing('loan_tape_entries', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to fetch loan tape entry: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let entry: Option<LoanTapeEntry> = result.take(0).map_err(|e| {
            error!("Failed to deserialize loan tape entry: {}", e);
            AppError::InternalError(format!("Failed to deserialize loan tape entry: {}", e))
        })?;
        Ok(entry)
    }

    /// List loan tape entries with filters and pagination
    pub async fn list_loan_tape_entries(
        &self,
        user_id: &str,
        query: &ListLoanTapeEntriesQuery,
    ) -> Result<(Vec<LoanTapeEntry>, usize), AppError> {
        debug!(
            "Listing loan tape entries for user {} with filters: {:?}",
            user_id, query
        );

        let mut sql = String::from("SELECT * FROM loan_tape_entries WHERE user_id = $user_id");
        let mut bindings = vec![("user_id", user_id.to_string())];

        if let Some(source_doc_id) = &query.source_document_id {
            sql.push_str(" AND source_document_id = $source_document_id");
            bindings.push(("source_document_id", source_doc_id.to_string()));
        }

        if let Some(status) = &query.correlation_status {
            let status_str = match status {
                CorrelationStatus::Pending => "pending",
                CorrelationStatus::PendingSuggestions => "pending_suggestions",
                CorrelationStatus::Confirmed => "confirmed",
                CorrelationStatus::ManuallyAssociated => "manually_associated",
            };
            sql.push_str(" AND correlation_status = $status");
            bindings.push(("status", status_str.to_string()));
        }

        sql.push_str(" ORDER BY created_at DESC");
        sql.push_str(&format!(" LIMIT {} START {}", query.limit, query.offset));

        let mut query_builder = self.db.query(&sql);
        for (key, value) in bindings {
            query_builder = query_builder.bind((key, value));
        }

        let mut result = query_builder.await.map_err(|e| {
            error!("Failed to list loan tape entries: {}", e);
            AppError::InternalError(format!("Database query failed: {}", e))
        })?;

        let entries: Vec<LoanTapeEntry> = result.take(0).unwrap_or_default();
        let total = entries.len(); // For now, return count of results

        info!(
            "Found {} loan tape entries for user {}",
            entries.len(),
            user_id
        );
        Ok((entries, total))
    }

    /// Update a loan tape entry
    pub async fn update_loan_tape_entry(&self, entry: &LoanTapeEntry) -> Result<(), AppError> {
        debug!("Updating loan tape entry: {}", entry.id);

        let entry_json = serde_json::to_value(entry).map_err(|e| {
            error!("Failed to serialize loan tape entry: {}", e);
            AppError::InternalError(format!("Failed to serialize loan tape entry: {}", e))
        })?;

        self.db
            .query("UPDATE type::thing('loan_tape_entries', $id) CONTENT $entry")
            .bind(("id", entry.id.to_string()))
            .bind(("entry", entry_json))
            .await
            .map_err(|e| {
                error!("Failed to update loan tape entry: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        info!("Updated loan tape entry: {}", entry.id);
        Ok(())
    }

    /// Get all loan tape entries for a source document
    pub async fn get_loan_tape_entries_by_source(
        &self,
        source_document_id: &Uuid,
    ) -> Result<Vec<LoanTapeEntry>, AppError> {
        debug!(
            "Fetching loan tape entries for source document: {}",
            source_document_id
        );

        let mut result = self
            .db
            .query("SELECT * FROM loan_tape_entries WHERE source_document_id = $source_document_id ORDER BY row_number ASC")
            .bind(("source_document_id", source_document_id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to fetch loan tape entries by source: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let entries: Vec<LoanTapeEntry> = result.take(0).unwrap_or_default();
        info!(
            "Found {} entries for source document {}",
            entries.len(),
            source_document_id
        );
        Ok(entries)
    }

    // ========================================
    // Document-Loan Tape Association Methods
    // ========================================

    /// Create a document-loan tape association
    pub async fn create_association(
        &self,
        association: &DocumentLoanTapeAssociation,
    ) -> Result<(), AppError> {
        debug!("Creating association: {}", association.id);

        let association_json = serde_json::to_value(association).map_err(|e| {
            error!("Failed to serialize association: {}", e);
            AppError::InternalError(format!("Failed to serialize association: {}", e))
        })?;

        self.db
            .query(
                "CREATE type::thing('document_loan_tape_associations', $id) CONTENT $association",
            )
            .bind(("id", association.id.to_string()))
            .bind(("association", association_json))
            .await
            .map_err(|e| {
                error!("Failed to create association: {}", e);
                AppError::InternalError(format!("Database insert failed: {}", e))
            })?;

        info!("Created association: {}", association.id);
        Ok(())
    }

    /// Get an association by ID
    pub async fn get_association(
        &self,
        id: &Uuid,
    ) -> Result<Option<DocumentLoanTapeAssociation>, AppError> {
        debug!("Fetching association: {}", id);

        let mut result = self
            .db
            .query("SELECT * FROM type::thing('document_loan_tape_associations', $id)")
            .bind(("id", id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to fetch association: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let association: Option<DocumentLoanTapeAssociation> = result.take(0).map_err(|e| {
            error!("Failed to deserialize association: {}", e);
            AppError::InternalError(format!("Failed to deserialize association: {}", e))
        })?;
        Ok(association)
    }

    /// Update an association
    pub async fn update_association(
        &self,
        association: &DocumentLoanTapeAssociation,
    ) -> Result<(), AppError> {
        debug!("Updating association: {}", association.id);

        let association_json = serde_json::to_value(association).map_err(|e| {
            error!("Failed to serialize association: {}", e);
            AppError::InternalError(format!("Failed to serialize association: {}", e))
        })?;

        self.db
            .query(
                "UPDATE type::thing('document_loan_tape_associations', $id) CONTENT $association",
            )
            .bind(("id", association.id.to_string()))
            .bind(("association", association_json))
            .await
            .map_err(|e| {
                error!("Failed to update association: {}", e);
                AppError::InternalError(format!("Database update failed: {}", e))
            })?;

        info!("Updated association: {}", association.id);
        Ok(())
    }

    /// List associations with filters and pagination
    pub async fn list_associations(
        &self,
        user_id: &str,
        query: &ListAssociationsQuery,
    ) -> Result<(Vec<DocumentLoanTapeAssociation>, usize), AppError> {
        debug!(
            "Listing associations for user {} with filters: {:?}",
            user_id, query
        );

        let mut sql =
            String::from("SELECT * FROM document_loan_tape_associations WHERE user_id = $user_id");
        let mut bindings = vec![("user_id", user_id.to_string())];

        if let Some(doc_id) = &query.document_id {
            sql.push_str(" AND document_id = $document_id");
            bindings.push(("document_id", doc_id.to_string()));
        }

        if let Some(entry_id) = &query.loan_tape_entry_id {
            sql.push_str(" AND loan_tape_entry_id = $loan_tape_entry_id");
            bindings.push(("loan_tape_entry_id", entry_id.to_string()));
        }

        if let Some(status) = &query.status {
            let status_str = match status {
                AssociationStatus::Suggested => "suggested",
                AssociationStatus::Confirmed => "confirmed",
                AssociationStatus::Rejected => "rejected",
                AssociationStatus::ManuallyCreated => "manually_created",
            };
            sql.push_str(" AND status = $status");
            bindings.push(("status", status_str.to_string()));
        }

        sql.push_str(" ORDER BY created_at DESC");
        sql.push_str(&format!(" LIMIT {} START {}", query.limit, query.offset));

        let mut query_builder = self.db.query(&sql);
        for (key, value) in bindings {
            query_builder = query_builder.bind((key, value));
        }

        let mut result = query_builder.await.map_err(|e| {
            error!("Failed to list associations: {}", e);
            AppError::InternalError(format!("Database query failed: {}", e))
        })?;

        let associations: Vec<DocumentLoanTapeAssociation> = result.take(0).unwrap_or_default();
        let total = associations.len(); // For now, return count of results

        info!(
            "Found {} associations for user {}",
            associations.len(),
            user_id
        );
        Ok((associations, total))
    }

    /// Get all associations for a document
    pub async fn get_associations_by_document(
        &self,
        document_id: &Uuid,
    ) -> Result<Vec<DocumentLoanTapeAssociation>, AppError> {
        debug!("Fetching associations for document: {}", document_id);

        let mut result = self
            .db
            .query("SELECT * FROM document_loan_tape_associations WHERE document_id = $document_id ORDER BY confidence_score DESC")
            .bind(("document_id", document_id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to fetch associations by document: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let associations: Vec<DocumentLoanTapeAssociation> = result.take(0).unwrap_or_default();
        info!(
            "Found {} associations for document {}",
            associations.len(),
            document_id
        );
        Ok(associations)
    }

    /// Get all associations for a loan tape entry
    pub async fn get_associations_by_entry(
        &self,
        loan_tape_entry_id: &Uuid,
    ) -> Result<Vec<DocumentLoanTapeAssociation>, AppError> {
        debug!(
            "Fetching associations for loan tape entry: {}",
            loan_tape_entry_id
        );

        let mut result = self
            .db
            .query("SELECT * FROM document_loan_tape_associations WHERE loan_tape_entry_id = $loan_tape_entry_id ORDER BY confidence_score DESC")
            .bind(("loan_tape_entry_id", loan_tape_entry_id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to fetch associations by entry: {}", e);
                AppError::InternalError(format!("Database query failed: {}", e))
            })?;

        let associations: Vec<DocumentLoanTapeAssociation> = result.take(0).unwrap_or_default();
        info!(
            "Found {} associations for entry {}",
            associations.len(),
            loan_tape_entry_id
        );
        Ok(associations)
    }

    /// Query covenants from documents with filtering and pagination
    ///
    /// Extracts covenants from the extraction_results field of documents in the documents table.
    /// Supports filtering by document_id, covenant_type, subtype, test_frequency, and full-text search.
    ///
    /// # Arguments
    /// * `query` - CovenantQuery struct with all filter parameters
    ///
    /// # Returns
    /// Tuple of (filtered covenant Vec, total count before pagination)
    pub async fn query_covenants_filtered(
        &self,
        query: &crate::models::covenant_query::CovenantQuery,
    ) -> Result<(Vec<serde_json::Value>, usize), AppError> {
        info!(
            "Querying covenants from documents table with filters: {:?}",
            query
        );

        // Build the SurrealDB query - use meta::id() to get just the string ID
        let query_str = if let Some(ref _doc_id) = query.document_id {
            "SELECT meta::id(id) as doc_id, extraction_results FROM documents WHERE id = type::thing('documents', $doc_id) AND extraction_results IS NOT NONE"
        } else {
            "SELECT meta::id(id) as doc_id, extraction_results FROM documents WHERE extraction_results IS NOT NONE"
        };

        let mut result = if let Some(ref doc_id) = query.document_id {
            self.db
                .query(query_str)
                .bind(("doc_id", doc_id.clone()))
                .await
        } else {
            self.db.query(query_str).await
        }
        .map_err(|e| {
            error!("Failed to query documents for covenants: {}", e);
            AppError::InternalError(format!("Covenant query failed: {}", e))
        })?;

        #[derive(Deserialize)]
        struct DocumentCovenantResult {
            doc_id: String,
            extraction_results: Option<Vec<ExtractionResult>>,
        }

        let documents: Vec<DocumentCovenantResult> = result.take(0).map_err(|e| {
            error!("Failed to parse covenant query results: {}", e);
            AppError::InternalError(format!("SurrealDB result parsing failed: {}", e))
        })?;

        // Extract and flatten covenants from all documents and extraction results
        let mut all_covenants = Vec::new();

        for doc in documents {
            let document_id = doc.doc_id;

            if let Some(extraction_results) = doc.extraction_results {
                for extraction_result in extraction_results {
                    // Check covenants in the main extraction object
                    for covenant in &extraction_result.extraction.covenants {
                        let mut covenant_json = serde_json::to_value(covenant).map_err(|e| {
                            error!("Failed to serialize covenant: {}", e);
                            AppError::InternalError(format!("Covenant serialization failed: {}", e))
                        })?;

                        if let Some(obj) = covenant_json.as_object_mut() {
                            obj.insert(
                                "source_document_id".to_string(),
                                serde_json::json!(document_id.clone()),
                            );
                        }

                        all_covenants.push(covenant_json);
                    }

                    // Also check covenants in additional_fields
                    if let Some(additional_fields_covenants) = extraction_result
                        .extraction
                        .additional_fields
                        .get("covenants")
                        .and_then(|v| v.as_array())
                    {
                        for covenant in additional_fields_covenants {
                            let mut covenant_json = covenant.clone();

                            if let Some(obj) = covenant_json.as_object_mut() {
                                obj.insert(
                                    "source_document_id".to_string(),
                                    serde_json::json!(document_id.clone()),
                                );
                            }

                            all_covenants.push(covenant_json);
                        }
                    }
                }
            }
        }

        info!(
            "Extracted {} total covenants from documents",
            all_covenants.len()
        );

        // Apply filters
        let mut filtered = all_covenants;

        // Filter by covenant_type (case-insensitive)
        if let Some(ref type_filter) = query.covenant_type {
            let type_lower = type_filter.to_lowercase();
            filtered.retain(|covenant| {
                if let Some(cov_type) = covenant.get("covenant_type").and_then(|v| v.as_str()) {
                    cov_type.to_lowercase() == type_lower
                } else {
                    false
                }
            });
        }

        // Filter by subtype (case-insensitive exact match)
        if let Some(ref subtype_filter) = query.subtype {
            let subtype_lower = subtype_filter.to_lowercase();
            filtered.retain(|covenant| {
                if let Some(subtype) = covenant.get("subtype").and_then(|v| v.as_str()) {
                    subtype.to_lowercase() == subtype_lower
                } else {
                    false
                }
            });
        }

        // Filter by test_frequency (case-insensitive exact match)
        if let Some(ref frequency_filter) = query.test_frequency {
            let frequency_lower = frequency_filter.to_lowercase();
            filtered.retain(|covenant| {
                if let Some(frequency) = covenant.get("test_frequency").and_then(|v| v.as_str()) {
                    frequency.to_lowercase() == frequency_lower
                } else {
                    false
                }
            });
        }

        // Full-text search (case-insensitive substring match in definition, subtype, requirements)
        if let Some(ref search_term) = query.search {
            let search_lower = search_term.to_lowercase();
            filtered.retain(|covenant| {
                // Search in definition
                if let Some(definition) = covenant.get("definition").and_then(|v| v.as_str()) {
                    if definition.to_lowercase().contains(&search_lower) {
                        return true;
                    }
                }

                // Search in subtype
                if let Some(subtype) = covenant.get("subtype").and_then(|v| v.as_str()) {
                    if subtype.to_lowercase().contains(&search_lower) {
                        return true;
                    }
                }

                // Search in requirements (serialize JSON to string)
                if let Some(requirements) = covenant.get("requirements") {
                    let req_str = requirements.to_string().to_lowercase();
                    if req_str.contains(&search_lower) {
                        return true;
                    }
                }

                false
            });
        }

        // Calculate total count before pagination
        let total_count = filtered.len();

        // Apply pagination
        let paginated = filtered
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .collect::<Vec<_>>();

        info!(
            "Retrieved {} covenants (total: {}) with filters: document_id={:?}, type={:?}, subtype={:?}, frequency={:?}, search={:?}",
            paginated.len(),
            total_count,
            query.document_id,
            query.covenant_type,
            query.subtype,
            query.test_frequency,
            query.search
        );

        Ok((paginated, total_count))
    }

    /// Initialize covenant table indexes for optimal query performance
    ///
    /// Creates indexes on document_id, user_id, covenant_type, and composite indexes
    /// for common query patterns. Safe to call multiple times - existing indexes won't error.
    pub async fn initialize_covenant_indexes(&self) -> Result<(), AppError> {
        info!("Creating indexes for covenants table");

        // Index on document_id for foreign key lookups
        self.db
            .query("DEFINE INDEX IF NOT EXISTS covenant_document_idx ON TABLE covenants FIELDS document_id")
            .await
            .map_err(|e| {
                AppError::InternalError(format!("Failed to create covenant_document_idx: {}", e))
            })?;

        // Index on user_id for tenant filtering
        self.db
            .query("DEFINE INDEX IF NOT EXISTS covenant_user_idx ON TABLE covenants FIELDS user_id")
            .await
            .map_err(|e| {
                AppError::InternalError(format!("Failed to create covenant_user_idx: {}", e))
            })?;

        // Index on covenant_type for category filtering
        self.db
            .query("DEFINE INDEX IF NOT EXISTS covenant_type_idx ON TABLE covenants FIELDS covenant_type")
            .await
            .map_err(|e| {
                AppError::InternalError(format!("Failed to create covenant_type_idx: {}", e))
            })?;

        // Composite index for common query pattern (user + document)
        self.db
            .query(
                "DEFINE INDEX IF NOT EXISTS covenant_user_doc_idx ON TABLE covenants FIELDS user_id, document_id",
            )
            .await
            .map_err(|e| {
                AppError::InternalError(format!("Failed to create covenant_user_doc_idx: {}", e))
            })?;

        info!("Successfully created covenant table indexes");
        Ok(())
    }

    /// Store covenants in dedicated table with fuzzy matching metadata
    ///
    /// Extracts covenants from extraction results and stores each as a separate record
    /// with fuzzy-matched subtype information. Handles both main covenant arrays and
    /// covenants in additional_fields.
    ///
    /// # Arguments
    /// * `document_id` - Source document UUID
    /// * `user_id` - Document owner for multi-tenant filtering
    /// * `extraction_results` - Extraction results containing covenants
    ///
    /// # Returns
    /// Number of covenants stored
    pub async fn store_covenants(
        &self,
        document_id: &Uuid,
        user_id: &str,
        extraction_results: &[ExtractionResult],
    ) -> Result<usize, AppError> {
        info!(
            "Storing covenants for document {} in dedicated table",
            document_id
        );

        let mut stored_count = 0;
        let now = Utc::now();

        // Add detailed logging about what we're processing
        debug!(
            "Processing {} extraction results for covenant storage",
            extraction_results.len()
        );

        let mut total_covenants_found = 0;
        let mut main_field_count = 0;
        let mut additional_field_count = 0;

        // Early validation - check if extraction results have any covenants
        let has_any_covenants = extraction_results.iter().any(|r| {
            !r.extraction.covenants.is_empty()
                || r.extraction
                    .additional_fields
                    .get("covenants")
                    .and_then(|v| v.as_array())
                    .is_some_and(|arr| !arr.is_empty())
        });

        if !has_any_covenants {
            warn!(
                "No covenants found in any extraction results for document {}. This may be expected for non-Credit Agreement documents.",
                document_id
            );
            return Ok(0);
        }

        for (result_idx, extraction_result) in extraction_results.iter().enumerate() {
            debug!(
                "Processing extraction result {} of {}",
                result_idx + 1,
                extraction_results.len()
            );
            debug!(
                "  Main covenants array length: {}",
                extraction_result.extraction.covenants.len()
            );

            total_covenants_found += extraction_result.extraction.covenants.len();
            main_field_count += extraction_result.extraction.covenants.len();

            // Process covenants from main extraction
            for (covenant_idx, covenant) in
                extraction_result.extraction.covenants.iter().enumerate()
            {
                debug!(
                    "  Processing main covenant {}: type={:?}, subtype='{}', definition_length={}",
                    covenant_idx, covenant.covenant_type, covenant.subtype, covenant.definition.len()
                );

                // Skip covenants with empty required fields
                if covenant.subtype.trim().is_empty() || covenant.definition.trim().is_empty() {
                    debug!(
                        "  Skipping covenant {} with empty required fields (subtype: '{}', definition: '{}')",
                        covenant_idx,
                        covenant.subtype,
                        if covenant.definition.len() > 50 {
                            format!("{}...", &covenant.definition[..50])
                        } else {
                            covenant.definition.clone()
                        }
                    );
                    continue;
                }

                // Skip definitions masquerading as covenants
                let def_lower = covenant.definition.trim().to_lowercase();
                let def_prefix = if def_lower.len() > 30 {
                    &def_lower[..30]
                } else {
                    &def_lower[..]
                };
                let definition_keywords = ["means ", "defined as", "definition:", "shall mean"];
                if definition_keywords
                    .iter()
                    .any(|kw| def_prefix.starts_with(kw) || def_prefix.contains(kw))
                {
                    debug!(
                        "  Skipping definition-like covenant {}: subtype='{}', definition starts with '{}'",
                        covenant_idx,
                        covenant.subtype,
                        if def_lower.len() > 50 { &def_lower[..50] } else { &def_lower }
                    );
                    continue;
                }

                // Convert covenant_type enum to string for fuzzy matching
                let covenant_type_str = match &covenant.covenant_type {
                    CovenantType::Financial => "Financial",
                    CovenantType::Reporting => "Reporting",
                    CovenantType::Affirmative => "Affirmative",
                    CovenantType::Negative => "Negative",
                    CovenantType::Operational => "Operational",
                    CovenantType::Consent => "Consent",
                    CovenantType::Performance => "Performance",
                    CovenantType::Other => {
                        debug!(
                            "  Skipping covenant {} with unknown/Other type (likely a definition): subtype='{}'",
                            covenant_idx, covenant.subtype
                        );
                        continue;
                    }
                };

                let covenant_id = Uuid::new_v4();

                // Perform fuzzy matching
                let match_result =
                    CovenantMatcher::match_subtype(&covenant.subtype, covenant_type_str);

                // Create covenant record
                let record = serde_json::json!({
                    "document_id": document_id.to_string(),
                    "user_id": user_id,
                    "covenant_type": covenant_type_str,
                    "subtype": covenant.subtype,
                    "definition": covenant.definition,
                    "test_frequency": covenant.test_frequency,
                    "requirements": covenant.requirements,
                    "actions_on_breach": covenant.actions_on_breach,
                    "section_reference": covenant.section_reference,
                    "matched_subtype": match_result.matched_subtype,
                    "match_confidence_score": match_result.confidence_score,
                    "match_method": match_result.match_method,
                    "extraction_result_index": result_idx,
                    "created_at": now.to_rfc3339(),
                    "updated_at": now.to_rfc3339(),
                });

                // Insert into covenants table
                self.db
                    .query("CREATE type::thing('covenants', $id) CONTENT $record")
                    .bind(("id", covenant_id.to_string()))
                    .bind(("record", record))
                    .await
                    .map_err(|e| {
                        error!("Failed to store covenant {}: {}", covenant_id, e);
                        AppError::InternalError(format!("Covenant storage failed: {}", e))
                    })?;

                stored_count += 1;

                if match_result.requires_review {
                    debug!(
                        "Stored covenant {} with low-confidence match (score: {:.3})",
                        covenant_id, match_result.confidence_score
                    );
                }
            }

            // Also process covenants from additional_fields if present
            if let Some(additional_covenants) = extraction_result
                .extraction
                .additional_fields
                .get("covenants")
                .and_then(|v| v.as_array())
            {
                debug!(
                    "  Additional_fields.covenants length: {}",
                    additional_covenants.len()
                );
                total_covenants_found += additional_covenants.len();
                additional_field_count += additional_covenants.len();

                for (covenant_idx, covenant_value) in additional_covenants.iter().enumerate() {
                    debug!(
                        "  Processing additional_fields covenant {}",
                        covenant_idx
                    );
                    // Parse as Covenant struct
                    let covenant: crate::models::covenant::Covenant =
                        serde_json::from_value(covenant_value.clone()).map_err(|e| {
                            error!(
                                "Failed to parse covenant from additional_fields at index {}: {}",
                                covenant_idx, e
                            );
                            warn!(
                                "Covenant value that failed to parse: {}",
                                serde_json::to_string_pretty(covenant_value).unwrap_or_else(|_| "Unable to serialize".to_string())
                            );
                            AppError::InternalError(format!("Covenant parsing failed: {}", e))
                        })?;

                    // Skip covenants with empty required fields
                    if covenant.subtype.trim().is_empty() || covenant.definition.trim().is_empty() {
                        debug!(
                            "  Skipping additional_fields covenant {} with empty required fields",
                            covenant_idx
                        );
                        continue;
                    }

                    // Skip definitions masquerading as covenants
                    let def_lower = covenant.definition.trim().to_lowercase();
                    let def_prefix = if def_lower.len() > 30 {
                        &def_lower[..30]
                    } else {
                        &def_lower[..]
                    };
                    let definition_keywords = ["means ", "defined as", "definition:", "shall mean"];
                    if definition_keywords
                        .iter()
                        .any(|kw| def_prefix.starts_with(kw) || def_prefix.contains(kw))
                    {
                        debug!(
                            "  Skipping definition-like additional_fields covenant {}: subtype='{}'",
                            covenant_idx, covenant.subtype
                        );
                        continue;
                    }

                    let covenant_type_str = match &covenant.covenant_type {
                        CovenantType::Financial => "Financial",
                        CovenantType::Reporting => "Reporting",
                        CovenantType::Affirmative => "Affirmative",
                        CovenantType::Negative => "Negative",
                        CovenantType::Operational => "Operational",
                        CovenantType::Consent => "Consent",
                        CovenantType::Performance => "Performance",
                        CovenantType::Other => {
                            debug!(
                                "  Skipping additional_fields covenant {} with unknown/Other type (likely a definition): subtype='{}'",
                                covenant_idx, covenant.subtype
                            );
                            continue;
                        }
                    };

                    let covenant_id = Uuid::new_v4();

                    let match_result =
                        CovenantMatcher::match_subtype(&covenant.subtype, covenant_type_str);

                    let record = serde_json::json!({
                        "document_id": document_id.to_string(),
                        "user_id": user_id,
                        "covenant_type": covenant_type_str,
                        "subtype": covenant.subtype,
                        "definition": covenant.definition,
                        "test_frequency": covenant.test_frequency,
                        "requirements": covenant.requirements,
                        "actions_on_breach": covenant.actions_on_breach,
                        "section_reference": covenant.section_reference,
                        "matched_subtype": match_result.matched_subtype,
                        "match_confidence_score": match_result.confidence_score,
                        "match_method": match_result.match_method,
                        "extraction_result_index": result_idx,
                        "created_at": now.to_rfc3339(),
                        "updated_at": now.to_rfc3339(),
                    });

                    self.db
                        .query("CREATE type::thing('covenants', $id) CONTENT $record")
                        .bind(("id", covenant_id.to_string()))
                        .bind(("record", record))
                        .await
                        .map_err(|e| {
                            error!("Failed to store additional covenant {}: {}", covenant_id, e);
                            AppError::InternalError(format!("Covenant storage failed: {}", e))
                        })?;

                    stored_count += 1;
                }
            }
        }

        // Comprehensive summary logging
        info!(
            "Covenant storage summary for document {}:",
            document_id
        );
        info!("  Total extraction results processed: {}", extraction_results.len());
        info!("  Covenants from main field: {}", main_field_count);
        info!("  Covenants from additional_fields: {}", additional_field_count);
        info!("  Total covenants found: {}", total_covenants_found);
        info!("  Successfully stored: {}", stored_count);

        if stored_count == 0 {
            warn!(
                "No covenants were stored for document {}! This may indicate: \
                (1) No covenants in extraction results, \
                (2) Parsing failures, or \
                (3) Empty covenant arrays. Check debug logs above for details.",
                document_id
            );
        } else if stored_count < total_covenants_found {
            warn!(
                "Only {} out of {} covenants were stored. Some may have failed to parse or store.",
                stored_count, total_covenants_found
            );
        } else {
            info!(
                "Successfully stored all {} covenants for document {}",
                stored_count, document_id
            );
        }

        Ok(stored_count)
    }

    /// Query covenants from dedicated table with filtering
    ///
    /// Replaces the extraction_results-based query with direct table access.
    /// Supports filtering by document_id, covenant_type, subtype, test_frequency,
    /// and full-text search across multiple fields.
    ///
    /// # Arguments
    /// * `query` - CovenantQuery with filters
    ///
    /// # Returns
    /// Tuple of (covenant records, total count)
    pub async fn query_covenants_from_table(
        &self,
        query: &CovenantQuery,
    ) -> Result<(Vec<serde_json::Value>, usize), AppError> {
        info!(
            "Querying covenants from dedicated table with filters: {:?}",
            query
        );

        // Build WHERE clause
        let mut conditions = vec!["1 = 1"]; // Always true base condition
        let mut bindings: Vec<(&str, String)> = Vec::new();

        if let Some(ref doc_id) = query.document_id {
            conditions.push("document_id = $doc_id");
            bindings.push(("doc_id", doc_id.clone()));
        }

        if let Some(ref covenant_type) = query.covenant_type {
            conditions.push("covenant_type = $covenant_type");
            bindings.push(("covenant_type", covenant_type.clone()));
        }

        if let Some(ref subtype) = query.subtype {
            // Match against both original subtype and matched_subtype
            conditions.push("(subtype = $subtype OR matched_subtype = $subtype)");
            bindings.push(("subtype", subtype.clone()));
        }

        if let Some(ref frequency) = query.test_frequency {
            conditions.push("test_frequency = $frequency");
            bindings.push(("frequency", frequency.clone()));
        }

        // Full-text search across definition, subtype, matched_subtype
        if let Some(ref search) = query.search {
            conditions.push(
                "(string::lowercase(definition) CONTAINS string::lowercase($search) OR string::lowercase(subtype) CONTAINS string::lowercase($search) OR string::lowercase(matched_subtype) CONTAINS string::lowercase($search))",
            );
            bindings.push(("search", search.clone()));
        }

        let where_clause = conditions.join(" AND ");

        // Count query
        let count_query = format!(
            "SELECT count() as total FROM covenants WHERE {}",
            where_clause
        );

        let mut count_builder = self.db.query(&count_query);
        for (key, value) in &bindings {
            count_builder = count_builder.bind((*key, value.clone()));
        }

        let mut count_result = count_builder.await.map_err(|e| {
            error!("Failed to count covenants: {}", e);
            AppError::InternalError(format!("Covenant count query failed: {}", e))
        })?;

        #[derive(Deserialize)]
        struct CountResult {
            total: i64,
        }

        let count_records: Vec<CountResult> = count_result.take(0).unwrap_or_default();
        let total = count_records
            .first()
            .map(|r| r.total as usize)
            .unwrap_or(0);

        // Data query with pagination
        let data_query = format!(
            "SELECT * FROM covenants WHERE {} ORDER BY created_at DESC LIMIT {} START {}",
            where_clause, query.limit, query.offset
        );

        let mut data_builder = self.db.query(&data_query);
        for (key, value) in &bindings {
            data_builder = data_builder.bind((*key, value.clone()));
        }

        let mut data_result = data_builder.await.map_err(|e| {
            error!("Failed to query covenants: {}", e);
            AppError::InternalError(format!("Covenant query failed: {}", e))
        })?;

        let covenants: Vec<serde_json::Value> = data_result.take(0).unwrap_or_default();

        info!(
            "Retrieved {} covenants (total: {}) from dedicated table",
            covenants.len(),
            total
        );

        Ok((covenants, total))
    }
}
