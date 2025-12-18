use crate::{
    config::SurrealDbConfig,
    error::AppError,
    models::{
        collateral::{CollateralPackage, CollateralQuery},
        collateral_item::CollateralItem,
        correlation::{AssociationStatus, DocumentLoanTapeAssociation, ListAssociationsQuery},
        covenant::{CovenantQuery, CovenantType},
        credit_agreement::CreditAgreementPackage,
        embedding::EmbeddingChunk,
        extraction::ExtractionResult,
        loan_tape::{CorrelationStatus, ListLoanTapeEntriesQuery, LoanTapeEntry},
        pipeline::{OcrMetadata, OcrResult, PipelineStatus},
    },
    services::collateral_processing::{
        CollateralEntityMatcher, CollateralItemExtractor, CovenantMatcher, EntityMatch,
    },
    utils::{format_for_log, truncate_safe},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::{engine::any::Any, opt::auth::Root, sql::Thing, Surreal};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Database covenant record with Thing ID
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CovenantRecord {
    id: Thing,
    document_id: String,
    user_id: String,
    covenant_type: String,
    subtype: String,
    definition: String,
    test_frequency: Option<String>,
    #[serde(deserialize_with = "deserialize_requirements")]
    requirements: Option<String>,
    actions_on_breach: Option<Vec<String>>,
    section_reference: Option<String>,
    matched_subtype: String,
    match_confidence_score: f64,
    match_method: String,
    extraction_result_index: usize,
    created_at: String,
    updated_at: String,
}

/// Custom deserializer for requirements field to handle both string and object formats
fn deserialize_requirements<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde_json::Value;

    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s)),
        Value::Object(_) => Ok(Some("{}".to_string())), // Convert empty objects to "{}"
        Value::Array(_) => Ok(Some(
            serde_json::to_string(&value).unwrap_or_else(|_| "[]".to_string()),
        )),
        Value::Bool(b) => Ok(Some(b.to_string())),
        Value::Number(n) => Ok(Some(n.to_string())),
    }
}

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

        let service = Self { db };

        // Initialize collateral table indexes
        if let Err(e) = service.initialize_collateral_indexes().await {
            warn!(
                "Failed to initialize collateral indexes (non-critical): {}",
                e
            );
        }

        Ok(service)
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
            // Check for covenants in credit_agreement structure
            r.extraction
                .get("credit_agreement")
                .and_then(|ca| ca.get("covenants"))
                .and_then(|v| v.as_array())
                .is_some_and(|arr| !arr.is_empty())
                // Also check top-level covenants field
                || r.extraction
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

        // OPTIMIZATION: Collect all covenant records first, then batch insert
        let mut covenant_records: Vec<(String, serde_json::Value)> = Vec::new();

        for (result_idx, extraction_result) in extraction_results.iter().enumerate() {
            debug!(
                "Processing extraction result {} of {}",
                result_idx + 1,
                extraction_results.len()
            );

            // Get covenants array from extraction JSON (could be in credit_agreement or top-level)
            let empty_vec = Vec::new();
            let covenants = extraction_result
                .extraction
                .get("credit_agreement")
                .and_then(|ca| ca.get("covenants"))
                .and_then(|v| v.as_array())
                .or_else(|| {
                    extraction_result
                        .extraction
                        .get("covenants")
                        .and_then(|v| v.as_array())
                })
                .unwrap_or(&empty_vec);

            debug!("  Covenants array length: {}", covenants.len());

            total_covenants_found += covenants.len();
            main_field_count += covenants.len();

            // Process covenants from extraction
            for (covenant_idx, covenant_value) in covenants.iter().enumerate() {
                // #region agent log
                let log_data = serde_json::json!({
                    "sessionId": "debug-session",
                    "runId": "run1",
                    "hypothesisId": "A",
                    "location": "document_db.rs:1587",
                    "message": "Before covenant deserialization",
                    "data": {
                        "covenant_idx": covenant_idx,
                        "covenant_json_keys": covenant_value.as_object().map(|o| o.keys().collect::<Vec<_>>()),
                        "covenant_json_preview": serde_json::to_string(covenant_value).unwrap_or_default().chars().take(200).collect::<String>()
                    },
                    "timestamp": chrono::Utc::now().timestamp_millis()
                });
                if let Ok(log_str) = serde_json::to_string(&log_data) {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                    {
                        use std::io::Write;
                        let _ = writeln!(file, "{}", log_str);
                    }
                }
                // #endregion

                // Parse covenant from JSON
                use crate::models::covenant::Covenant;
                let covenant: Covenant = match serde_json::from_value::<Covenant>(
                    covenant_value.clone(),
                ) {
                    Ok(c) => {
                        // #region agent log
                        let log_data = serde_json::json!({
                            "sessionId": "debug-session",
                            "runId": "run1",
                            "hypothesisId": "A",
                            "location": "document_db.rs:1590",
                            "message": "Covenant deserialization SUCCESS",
                            "data": {
                                "covenant_idx": covenant_idx,
                                "covenant_type": format!("{:?}", c.covenant_type),
                                "subtype": c.subtype.clone(),
                                "definition_length": c.definition.len(),
                                "has_requirements": c.requirements.is_some()
                            },
                            "timestamp": chrono::Utc::now().timestamp_millis()
                        });
                        if let Ok(log_str) = serde_json::to_string(&log_data) {
                            if let Ok(mut file) = std::fs::OpenOptions::new()
                                .create(true)
                                .append(true)
                                .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                            {
                                use std::io::Write;
                                let _ = writeln!(file, "{}", log_str);
                            }
                        }
                        // #endregion
                        c
                    }
                    Err(e) => {
                        // #region agent log
                        let log_data = serde_json::json!({
                            "sessionId": "debug-session",
                            "runId": "run1",
                            "hypothesisId": "A",
                            "location": "document_db.rs:1590",
                            "message": "Covenant deserialization FAILED",
                            "data": {
                                "covenant_idx": covenant_idx,
                                "error": e.to_string(),
                                "covenant_json": serde_json::to_string(covenant_value).unwrap_or_default(),
                                "expected_fields": ["definition", "covenant_type", "subtype"],
                                "actual_fields": covenant_value.as_object().map(|o| o.keys().collect::<Vec<_>>())
                            },
                            "timestamp": chrono::Utc::now().timestamp_millis()
                        });
                        if let Ok(log_str) = serde_json::to_string(&log_data) {
                            if let Ok(mut file) = std::fs::OpenOptions::new()
                                .create(true)
                                .append(true)
                                .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                            {
                                use std::io::Write;
                                let _ = writeln!(file, "{}", log_str);
                            }
                        }
                        // #endregion
                        warn!("Failed to parse covenant {}: {}", covenant_idx, e);
                        continue;
                    }
                };

                debug!(
                    "  Processing covenant {}: type={:?}, subtype='{}', definition_length={}",
                    covenant_idx,
                    covenant.covenant_type,
                    covenant.subtype,
                    covenant.definition.len()
                );

                // #region agent log
                let log_data = serde_json::json!({
                    "sessionId": "debug-session",
                    "runId": "run1",
                    "hypothesisId": "B",
                    "location": "document_db.rs:1607",
                    "message": "Checking covenant required fields",
                    "data": {
                        "covenant_idx": covenant_idx,
                        "subtype_empty": covenant.subtype.trim().is_empty(),
                        "definition_empty": covenant.definition.trim().is_empty(),
                        "subtype": covenant.subtype.clone(),
                        "definition_preview": covenant.definition.chars().take(100).collect::<String>()
                    },
                    "timestamp": chrono::Utc::now().timestamp_millis()
                });
                if let Ok(log_str) = serde_json::to_string(&log_data) {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                    {
                        use std::io::Write;
                        let _ = writeln!(file, "{}", log_str);
                    }
                }
                // #endregion

                // Skip covenants with empty required fields
                if covenant.subtype.trim().is_empty() || covenant.definition.trim().is_empty() {
                    debug!(
                        "  Skipping covenant {} with empty required fields (subtype: '{}', definition: '{}')",
                        covenant_idx,
                        covenant.subtype,
                        format_for_log(&covenant.definition, 50)
                    );
                    continue;
                }

                // Skip definitions masquerading as covenants
                let def_lower = covenant.definition.trim().to_lowercase();
                let def_prefix = truncate_safe(&def_lower, 30);
                let definition_keywords = ["means ", "defined as", "definition:", "shall mean"];
                if definition_keywords
                    .iter()
                    .any(|kw| def_prefix.starts_with(kw) || def_prefix.contains(kw))
                {
                    debug!(
                        "  Skipping definition-like covenant {}: subtype='{}', definition starts with '{}'",
                        covenant_idx,
                        covenant.subtype,
                        truncate_safe(&def_lower, 50)
                    );
                    continue;
                }

                // #region agent log
                let log_data = serde_json::json!({
                    "sessionId": "debug-session",
                    "runId": "run1",
                    "hypothesisId": "C",
                    "location": "document_db.rs:1635",
                    "message": "Converting covenant_type enum",
                    "data": {
                        "covenant_idx": covenant_idx,
                        "covenant_type_enum": format!("{:?}", covenant.covenant_type),
                        "requirements_present": covenant.requirements.is_some(),
                        "requirements_type": covenant.requirements.as_ref().map(|r| {
                            if r.is_object() { "object" }
                            else if r.is_array() { "array" }
                            else if r.is_string() { "string" }
                            else if r.is_number() { "number" }
                            else if r.is_boolean() { "boolean" }
                            else if r.is_null() { "null" }
                            else { "unknown" }
                        })
                    },
                    "timestamp": chrono::Utc::now().timestamp_millis()
                });
                if let Ok(log_str) = serde_json::to_string(&log_data) {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                    {
                        use std::io::Write;
                        let _ = writeln!(file, "{}", log_str);
                    }
                }
                // #endregion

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
                        // #region agent log
                        let log_data = serde_json::json!({
                            "sessionId": "debug-session",
                            "runId": "run1",
                            "hypothesisId": "C",
                            "location": "document_db.rs:1643",
                            "message": "Skipping covenant with Other type",
                            "data": {
                                "covenant_idx": covenant_idx,
                                "subtype": covenant.subtype.clone()
                            },
                            "timestamp": chrono::Utc::now().timestamp_millis()
                        });
                        if let Ok(log_str) = serde_json::to_string(&log_data) {
                            if let Ok(mut file) = std::fs::OpenOptions::new()
                                .create(true)
                                .append(true)
                                .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                            {
                                use std::io::Write;
                                let _ = writeln!(file, "{}", log_str);
                            }
                        }
                        // #endregion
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

                // #region agent log
                let requirements_str = covenant
                    .requirements
                    .as_ref()
                    .map(|r| serde_json::to_string(r).unwrap_or_else(|_| "{}".to_string()))
                    .unwrap_or_else(|| "{}".to_string());
                let log_data = serde_json::json!({
                    "sessionId": "debug-session",
                    "runId": "run1",
                    "hypothesisId": "D",
                    "location": "document_db.rs:1659",
                    "message": "Creating covenant record",
                    "data": {
                        "covenant_idx": covenant_idx,
                        "requirements_serialized": requirements_str.clone(),
                        "requirements_length": requirements_str.len(),
                        "requirements_is_empty": requirements_str == "{}" || requirements_str.is_empty()
                    },
                    "timestamp": chrono::Utc::now().timestamp_millis()
                });
                if let Ok(log_str) = serde_json::to_string(&log_data) {
                    if let Ok(mut file) = std::fs::OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
                    {
                        use std::io::Write;
                        let _ = writeln!(file, "{}", log_str);
                    }
                }
                // #endregion

                // Create covenant record
                let record = serde_json::json!({
                    "document_id": document_id.to_string(),
                    "user_id": user_id,
                    "covenant_type": covenant_type_str,
                    "subtype": covenant.subtype,
                    "definition": covenant.definition,
                    "test_frequency": covenant.test_frequency,
                    "requirements": requirements_str,
                    "actions_on_breach": covenant.actions_on_breach,
                    "section_reference": covenant.section_reference,
                    "matched_subtype": match_result.matched_subtype,
                    "match_confidence_score": match_result.confidence_score,
                    "match_method": match_result.match_method,
                    "extraction_result_index": result_idx,
                    "created_at": now.to_rfc3339(),
                    "updated_at": now.to_rfc3339(),
                });

                // OPTIMIZATION: Collect record for batch insert instead of inserting immediately
                covenant_records.push((covenant_id.to_string(), record));

                if match_result.requires_review {
                    debug!(
                        "Collected covenant {} with low-confidence match (score: {:.3})",
                        covenant_id, match_result.confidence_score
                    );
                }
            }

            // Note: With the new JSON structure, we already processed all covenants above
            // (both from credit_agreement.covenants and top-level covenants)
            // This section is kept for backwards compatibility but will typically be empty
            let additional_covenants: &Vec<serde_json::Value> = &Vec::new();
            if false {
                // Disabled - already processed above
                debug!(
                    "  Additional_fields.covenants length: {}",
                    additional_covenants.len()
                );
                total_covenants_found += additional_covenants.len();
                additional_field_count += additional_covenants.len();

                for (covenant_idx, covenant_value) in additional_covenants.iter().enumerate() {
                    debug!("  Processing additional_fields covenant {}", covenant_idx);
                    // Parse as Covenant struct
                    let covenant: crate::models::covenant::Covenant =
                        serde_json::from_value(covenant_value.clone()).map_err(|e| {
                            error!(
                                "Failed to parse covenant from additional_fields at index {}: {}",
                                covenant_idx, e
                            );
                            warn!(
                                "Covenant value that failed to parse: {}",
                                serde_json::to_string_pretty(covenant_value)
                                    .unwrap_or_else(|_| "Unable to serialize".to_string())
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
                    let def_prefix = truncate_safe(&def_lower, 30);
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
                        "requirements": covenant.requirements.as_ref().map(|r| serde_json::to_string(r).unwrap_or_else(|_| "{}".to_string())).unwrap_or_else(|| "{}".to_string()),
                        "actions_on_breach": covenant.actions_on_breach,
                        "section_reference": covenant.section_reference,
                        "matched_subtype": match_result.matched_subtype,
                        "match_confidence_score": match_result.confidence_score,
                        "match_method": match_result.match_method,
                        "extraction_result_index": result_idx,
                        "created_at": now.to_rfc3339(),
                        "updated_at": now.to_rfc3339(),
                    });

                    // OPTIMIZATION: Collect record for batch insert
                    covenant_records.push((covenant_id.to_string(), record));
                }
            }
        }

        // OPTIMIZATION: Batch insert all collected covenant records
        let stored_count = covenant_records.len();

        if covenant_records.is_empty() {
            warn!(
                "No covenants to store for document {}. This may be expected for non-Credit Agreement documents.",
                document_id
            );
            return Ok(0);
        }

        info!(
            "Batch inserting {} covenant records for document {}",
            stored_count, document_id
        );

        // Insert all records in a single batch operation
        for (covenant_id, record) in covenant_records {
            self.db
                .query("CREATE type::thing('covenants', $id) CONTENT $record")
                .bind(("id", covenant_id.clone()))
                .bind(("record", record))
                .await
                .map_err(|e| {
                    error!("Failed to store covenant {} in batch: {}", covenant_id, e);
                    AppError::InternalError(format!("Batch covenant storage failed: {}", e))
                })?;
        }

        // Comprehensive summary logging
        info!("Covenant storage summary for document {}:", document_id);
        info!(
            "  Total extraction results processed: {}",
            extraction_results.len()
        );
        info!("  Covenants from main field: {}", main_field_count);
        info!(
            "  Covenants from additional_fields: {}",
            additional_field_count
        );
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

        // Use query() with proper struct deserialization
        debug!("Querying covenants table using raw query");

        let mut result = self
            .db
            .query("SELECT * FROM covenants")
            .await
            .map_err(|e| {
                error!("Failed to query covenants table: {}", e);
                AppError::InternalError(format!("Covenant query failed: {}", e))
            })?;

        // Take the results using the CovenantRecord struct that handles Thing IDs
        let covenant_records: Vec<CovenantRecord> = result.take(0).map_err(|e| {
            error!("Failed to take covenants from result: {}", e);
            AppError::InternalError(format!("Failed to extract covenants: {}", e))
        })?;

        debug!(
            "Retrieved {} total covenants from database",
            covenant_records.len()
        );

        // Convert to JSON values for filtering
        let all_covenants: Vec<serde_json::Value> = covenant_records
            .into_iter()
            .map(|record| {
                serde_json::json!({
                    "id": record.id.to_string(),
                    "document_id": record.document_id,
                    "user_id": record.user_id,
                    "covenant_type": record.covenant_type,
                    "subtype": record.subtype,
                    "definition": record.definition,
                    "test_frequency": record.test_frequency,
                    "requirements": record.requirements,
                    "actions_on_breach": record.actions_on_breach,
                    "section_reference": record.section_reference,
                    "matched_subtype": record.matched_subtype,
                    "match_confidence_score": record.match_confidence_score,
                    "match_method": record.match_method,
                    "extraction_result_index": record.extraction_result_index,
                    "created_at": record.created_at,
                    "updated_at": record.updated_at,
                })
            })
            .collect();

        debug!("Converted {} covenants to JSON", all_covenants.len());

        // Debug: Log document_id filter if present
        if let Some(ref doc_id) = query.document_id {
            debug!("Filtering covenants by document_id: {}", doc_id);
            if let Some(first_covenant) = all_covenants.first() {
                if let Some(covenant_doc_id) =
                    first_covenant.get("document_id").and_then(|v| v.as_str())
                {
                    debug!(
                        "First covenant document_id: '{}' (query: '{}')",
                        covenant_doc_id, doc_id
                    );
                } else {
                    debug!("First covenant has no document_id field");
                }
            }
        }

        // Filter in memory (for now, to get it working)
        let mut filtered: Vec<serde_json::Value> = all_covenants
            .into_iter()
            .filter(|covenant| {
                // Filter by document_id
                if let Some(ref doc_id) = query.document_id {
                    if let Some(covenant_doc_id) =
                        covenant.get("document_id").and_then(|v| v.as_str())
                    {
                        if covenant_doc_id != doc_id {
                            debug!(
                                "Covenant document_id '{}' doesn't match query '{}'",
                                covenant_doc_id, doc_id
                            );
                            return false;
                        }
                    } else {
                        debug!("Covenant missing document_id field");
                        return false;
                    }
                }

                // Filter by covenant_type
                if let Some(ref cov_type) = query.covenant_type {
                    if let Some(covenant_type) =
                        covenant.get("covenant_type").and_then(|v| v.as_str())
                    {
                        if !covenant_type.eq_ignore_ascii_case(cov_type) {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }

                // Filter by subtype
                if let Some(ref subtype_filter) = query.subtype {
                    let subtype_match = covenant
                        .get("subtype")
                        .and_then(|v| v.as_str())
                        .map(|s| s.eq_ignore_ascii_case(subtype_filter))
                        .unwrap_or(false);

                    let matched_subtype_match = covenant
                        .get("matched_subtype")
                        .and_then(|v| v.as_str())
                        .map(|s| s.eq_ignore_ascii_case(subtype_filter))
                        .unwrap_or(false);

                    if !subtype_match && !matched_subtype_match {
                        return false;
                    }
                }

                // Filter by test_frequency
                if let Some(ref frequency) = query.test_frequency {
                    if let Some(test_freq) = covenant.get("test_frequency").and_then(|v| v.as_str())
                    {
                        if !test_freq.eq_ignore_ascii_case(frequency) {
                            return false;
                        }
                    } else {
                        return false;
                    }
                }

                // Search filter
                if let Some(ref search_term) = query.search {
                    let search_lower = search_term.to_lowercase();
                    let definition_match = covenant
                        .get("definition")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_lowercase().contains(&search_lower))
                        .unwrap_or(false);

                    let subtype_match = covenant
                        .get("subtype")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_lowercase().contains(&search_lower))
                        .unwrap_or(false);

                    let matched_subtype_match = covenant
                        .get("matched_subtype")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_lowercase().contains(&search_lower))
                        .unwrap_or(false);

                    if !definition_match && !subtype_match && !matched_subtype_match {
                        return false;
                    }
                }

                true
            })
            .collect();

        let total = filtered.len();

        // Sort by created_at DESC
        filtered.sort_by(|a, b| {
            let a_created = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
            let b_created = b.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
            b_created.cmp(a_created)
        });

        // Apply pagination
        let covenants: Vec<serde_json::Value> = filtered
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .collect();

        info!(
            "Retrieved {} covenants (total: {}) from dedicated table",
            covenants.len(),
            total
        );

        Ok((covenants, total))
    }

    /// Merge multiple collateral packages from different document sections into one complete package
    ///
    /// Since documents are split into sections for extraction, entity names might appear in one section
    /// while collateral details appear in others. This function merges all partial packages into a
    /// complete collateral package.
    ///
    /// Merge strategy:
    /// - Strings: Use first non-empty value
    /// - Booleans: Use OR logic (true if any section has true)
    /// - Arrays: Concatenate and deduplicate
    /// - Nested objects: Recursively merge
    fn merge_collateral_packages(packages: Vec<CollateralPackage>) -> CollateralPackage {
        if packages.is_empty() {
            panic!("Cannot merge empty packages list");
        }

        if packages.len() == 1 {
            return packages.into_iter().next().unwrap();
        }

        info!("📦 Merging {} collateral packages", packages.len());

        let mut merged = packages[0].clone();

        for package in packages.iter().skip(1) {
            // Merge entity names (use first non-empty)
            if merged
                .grantor_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .grantor_name
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.grantor_name = package.grantor_name.clone();
            }
            if merged
                .secured_party_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .secured_party_name
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.secured_party_name = package.secured_party_name.clone();
            }
            if merged.agreement_date.is_none() {
                merged.agreement_date = package.agreement_date.clone();
            }
            if merged.governing_law_jurisdiction.is_none() {
                merged.governing_law_jurisdiction = package.governing_law_jurisdiction.clone();
            }

            // Merge Article 9 collateral (OR logic for included flags)
            merged.article_9_collateral.accounts.included |=
                package.article_9_collateral.accounts.included;
            if merged.article_9_collateral.accounts.description.is_none() {
                merged.article_9_collateral.accounts.description =
                    package.article_9_collateral.accounts.description.clone();
            }
            merged.article_9_collateral.equipment.included |=
                package.article_9_collateral.equipment.included;
            if merged.article_9_collateral.equipment.description.is_none() {
                merged.article_9_collateral.equipment.description =
                    package.article_9_collateral.equipment.description.clone();
            }
            merged.article_9_collateral.inventory.included |=
                package.article_9_collateral.inventory.included;
            if merged.article_9_collateral.inventory.description.is_none() {
                merged.article_9_collateral.inventory.description =
                    package.article_9_collateral.inventory.description.clone();
            }
            merged.article_9_collateral.intellectual_property.included |=
                package.article_9_collateral.intellectual_property.included;
            merged.article_9_collateral.deposit_accounts.included |=
                package.article_9_collateral.deposit_accounts.included;
            merged.article_9_collateral.investment_property.included |=
                package.article_9_collateral.investment_property.included;
            if merged
                .article_9_collateral
                .investment_property
                .description
                .is_none()
            {
                merged.article_9_collateral.investment_property.description = package
                    .article_9_collateral
                    .investment_property
                    .description
                    .clone();
            }
            merged.article_9_collateral.general_intangibles.included |=
                package.article_9_collateral.general_intangibles.included;
            if merged
                .article_9_collateral
                .general_intangibles
                .description
                .is_none()
            {
                merged.article_9_collateral.general_intangibles.description = package
                    .article_9_collateral
                    .general_intangibles
                    .description
                    .clone();
            }
            merged.article_9_collateral.chattel_paper.included |=
                package.article_9_collateral.chattel_paper.included;
            if merged
                .article_9_collateral
                .chattel_paper
                .description
                .is_none()
            {
                merged.article_9_collateral.chattel_paper.description = package
                    .article_9_collateral
                    .chattel_paper
                    .description
                    .clone();
            }
            merged.article_9_collateral.documents.included |=
                package.article_9_collateral.documents.included;
            if merged.article_9_collateral.documents.description.is_none() {
                merged.article_9_collateral.documents.description =
                    package.article_9_collateral.documents.description.clone();
            }
            merged.article_9_collateral.goods.included |=
                package.article_9_collateral.goods.included;
            if merged.article_9_collateral.goods.description.is_none() {
                merged.article_9_collateral.goods.description =
                    package.article_9_collateral.goods.description.clone();
            }
            merged.article_9_collateral.instruments.included |=
                package.article_9_collateral.instruments.included;
            if merged
                .article_9_collateral
                .instruments
                .description
                .is_none()
            {
                merged.article_9_collateral.instruments.description =
                    package.article_9_collateral.instruments.description.clone();
            }
            merged.article_9_collateral.books_and_records.included |=
                package.article_9_collateral.books_and_records.included;
            if merged
                .article_9_collateral
                .books_and_records
                .description
                .is_none()
            {
                merged.article_9_collateral.books_and_records.description = package
                    .article_9_collateral
                    .books_and_records
                    .description
                    .clone();
            }
            merged.article_9_collateral.fixtures.included |=
                package.article_9_collateral.fixtures.included;
            if merged.article_9_collateral.fixtures.description.is_none() {
                merged.article_9_collateral.fixtures.description =
                    package.article_9_collateral.fixtures.description.clone();
            }
            merged.article_9_collateral.letter_of_credit_rights.included |= package
                .article_9_collateral
                .letter_of_credit_rights
                .included;
            if merged
                .article_9_collateral
                .letter_of_credit_rights
                .description
                .is_none()
            {
                merged
                    .article_9_collateral
                    .letter_of_credit_rights
                    .description = package
                    .article_9_collateral
                    .letter_of_credit_rights
                    .description
                    .clone();
            }
            merged.article_9_collateral.commercial_tort_claims.included |=
                package.article_9_collateral.commercial_tort_claims.included;

            // Merge pledged securities
            if let Some(ref pkg_pledged) = package.pledged_securities {
                if let Some(ref mut merged_pledged) = merged.pledged_securities {
                    merged_pledged
                        .pledged_equity
                        .extend(pkg_pledged.pledged_equity.clone());
                    merged_pledged
                        .pledged_debt
                        .extend(pkg_pledged.pledged_debt.clone());
                } else {
                    merged.pledged_securities = package.pledged_securities.clone();
                }
            }

            // Merge cash collateral
            if let Some(package_cash) = &package.cash_collateral {
                if let Some(merged_cash) = &mut merged.cash_collateral {
                    merged_cash.included |= package_cash.included;
                    merged_cash.cash_dominion_required |= package_cash.cash_dominion_required;
                    merged_cash.lockbox_required |= package_cash.lockbox_required;
                    if merged_cash.minimum_amount.is_none() {
                        merged_cash.minimum_amount = package_cash.minimum_amount;
                    }
                } else {
                    merged.cash_collateral = package.cash_collateral.clone();
                }
            }

            // Merge perfection requirements
            if let Some(package_perfection) = &package.perfection_requirements {
                if let Some(merged_perfection) = &mut merged.perfection_requirements {
                    merged_perfection.ucc_filing_required |= package_perfection.ucc_filing_required;
                    merged_perfection.control_agreements_required |=
                        package_perfection.control_agreements_required;
                    merged_perfection.possession_required |= package_perfection.possession_required;
                    if let Some(ref jurisdictions) = package_perfection.ucc_filing_jurisdictions {
                        merged_perfection
                            .ucc_filing_jurisdictions
                            .get_or_insert_with(Vec::new)
                            .extend(jurisdictions.clone());
                    }
                } else {
                    merged.perfection_requirements = package.perfection_requirements.clone();
                }
            }

            // Merge proceeds and products
            if let Some(package_proceeds) = &package.proceeds_and_products {
                if let Some(merged_proceeds) = &mut merged.proceeds_and_products {
                    merged_proceeds.included |= package_proceeds.included;
                    if merged_proceeds.description.is_none() {
                        merged_proceeds.description = package_proceeds.description.clone();
                    }
                } else {
                    merged.proceeds_and_products = package.proceeds_and_products.clone();
                }
            }

            // Merge excluded assets
            if let Some(package_excluded) = &package.excluded_assets {
                merged
                    .excluded_assets
                    .get_or_insert_with(Vec::new)
                    .extend(package_excluded.clone());
            }

            // Merge cross-collateralization
            merged
                .cross_collateralization
                .applies_to_multiple_facilities |= package
                .cross_collateralization
                .applies_to_multiple_facilities;
            if merged
                .cross_collateralization
                .secured_obligations_description
                .is_none()
            {
                merged
                    .cross_collateralization
                    .secured_obligations_description = package
                    .cross_collateralization
                    .secured_obligations_description
                    .clone();
            }

            // Merge borrowing_base (use first non-None)
            if merged.borrowing_base.is_none() && package.borrowing_base.is_some() {
                merged.borrowing_base = package.borrowing_base.clone();
            }

            // Merge enforcement_and_release (use first non-None)
            if merged.enforcement_and_release.is_none() && package.enforcement_and_release.is_some()
            {
                merged.enforcement_and_release = package.enforcement_and_release.clone();
            }
        }

        // Deduplicate arrays
        if let Some(ref mut perfection_reqs) = merged.perfection_requirements {
            if let Some(ref mut jurisdictions) = perfection_reqs.ucc_filing_jurisdictions {
                jurisdictions.sort();
                jurisdictions.dedup();
            }
        }

        info!("✅ Merge complete");
        merged
    }

    /// Store collaterals in dedicated table with entity name normalization
    ///
    /// Extracts collateral packages from extraction results (Security Agreements and Credit Agreements)
    /// and stores them in a dedicated `collaterals` table with fuzzy-matched entity names.
    ///
    /// # Arguments
    /// * `document_id` - Source document UUID
    /// * `user_id` - Document owner for multi-tenant filtering
    /// * `extraction_results` - Extraction results containing collateral packages
    ///
    /// # Returns
    /// Tuple of (number of collateral packages stored, vector of collateral items stored)
    pub async fn store_collaterals(
        &self,
        document_id: &Uuid,
        user_id: &str,
        extraction_results: &[ExtractionResult],
    ) -> Result<(usize, Vec<CollateralItem>), AppError> {
        info!(
            "Storing collaterals for document {} in dedicated table",
            document_id
        );

        // STRATEGY: Merge all collateral packages from all sections into one complete package
        // Since the document is split into sections, entity names might be in section 1,
        // pledged securities in section 2, and Article 9 collateral in section 3.
        // We need to merge them together to get the complete picture for item extraction.

        info!(
            "🔄 Collecting collateral packages from {} extraction results to merge",
            extraction_results.len()
        );
        let mut all_packages: Vec<CollateralPackage> = Vec::new();

        // Extract collateral packages from extraction results
        // Look in additional_fields.collateral_package
        for (result_idx, extraction_result) in extraction_results.iter().enumerate() {
            // DEBUG: Log extraction JSON keys
            info!(
                "🔍 Checking extraction result {} for collateral_package. extraction keys: {:?}",
                result_idx,
                if extraction_result.extraction.is_object() {
                    extraction_result
                        .extraction
                        .as_object()
                        .map(|obj| obj.keys().collect::<Vec<_>>())
                        .unwrap_or_default()
                } else {
                    vec![]
                }
            );

            if let Some(collateral_value) = extraction_result.extraction.get("collateral_package") {
                info!(
                    "✅ Found collateral_package in extraction result {} for document {}",
                    result_idx, document_id
                );

                // DEBUG: Log the raw collateral value
                if let Ok(pretty) = serde_json::to_string_pretty(collateral_value) {
                    info!("📦 Raw collateral_package value:\n{}", pretty);
                }

                // Parse as CollateralPackage
                let collateral_package: CollateralPackage =
                    serde_json::from_value(collateral_value.clone()).map_err(|e| {
                        error!("❌ Failed to parse collateral package: {}", e);
                        warn!(
                            "Collateral value that failed to parse: {}",
                            serde_json::to_string_pretty(collateral_value)
                                .unwrap_or_else(|_| "Unable to serialize".to_string())
                        );
                        AppError::InternalError(format!("Collateral parsing failed: {}", e))
                    })?;

                // DEBUG: Log parsed collateral details
                info!(
                    "📋 Section {} collateral: grantor='{}', secured_party='{}', has_pledged_securities={}, article_9_accounts={}, article_9_equipment={}, article_9_inventory={}",
                    result_idx,
                    collateral_package.grantor_name.as_deref().unwrap_or("None"),
                    collateral_package.secured_party_name.as_deref().unwrap_or("None"),
                    collateral_package.pledged_securities.is_some(),
                    collateral_package.article_9_collateral.accounts.included,
                    collateral_package.article_9_collateral.equipment.included,
                    collateral_package.article_9_collateral.inventory.included
                );

                // Add to collection for merging
                all_packages.push(collateral_package);
            } else {
                warn!(
                    "❌ No collateral_package found in extraction result {} additional_fields",
                    result_idx
                );
            }
        }

        // MERGE all collected packages into one complete package
        if all_packages.is_empty() {
            warn!(
                "No collateral packages to store for document {}. This may be expected for non-Security Agreement documents.",
                document_id
            );
            return Ok((0, Vec::new()));
        }

        info!(
            "🔀 Merging {} collateral packages from different sections",
            all_packages.len()
        );
        let merged_package = Self::merge_collateral_packages(all_packages);

        info!(
            "✅ Merged package: grantor='{}', secured_party='{}', has_pledged_securities={}, article_9_accounts={}, article_9_equipment={}, article_9_inventory={}",
            merged_package.grantor_name.as_deref().unwrap_or("None"),
            merged_package.secured_party_name.as_deref().unwrap_or("None"),
            merged_package.pledged_securities.is_some(),
            merged_package.article_9_collateral.accounts.included,
            merged_package.article_9_collateral.equipment.included,
            merged_package.article_9_collateral.inventory.included
        );

        // Check for entity identification - use grantor_name or issuer_name from pledged securities
        let mut grantor_name = merged_package.grantor_name.as_deref().unwrap_or("");
        let issuer_name = merged_package
            .pledged_securities
            .as_ref()
            .and_then(|ps| ps.pledged_equity.first())
            .and_then(|pe| pe.issuer_name.as_deref())
            .unwrap_or("");

        // Use "Borrower" as fallback if both grantor_name and issuer_name are empty
        if grantor_name.trim().is_empty() && issuer_name.trim().is_empty() {
            grantor_name = "Borrower";
            info!(
                "Using 'Borrower' as fallback entity name for collateral package with no grantor_name or issuer_name"
            );
        }

        // Skip if grantor name appears to be from extraction template examples (hallucinated)
        let template_examples = [
            "ABC Corporation",
            "Sample Corp",
            "Test Bank, N.A.",
            "Example Company",
            "XYZ Corp",
        ];
        let secured_party_name = merged_package.secured_party_name.as_deref().unwrap_or("");

        // Check for template examples in grantor_name, issuer_name, and secured_party_name
        let entity_names_to_check = [grantor_name, issuer_name, secured_party_name];
        let has_template_example = entity_names_to_check.iter().any(|name| {
            !name.trim().is_empty()
                && template_examples
                    .iter()
                    .any(|example| name.to_lowercase().contains(&example.to_lowercase()))
        });

        if has_template_example {
            warn!(
                "⚠️  Entity names appear to be hallucinated from extraction template (grantor: '{}', issuer: '{}', secured_party: '{}'). Skipping storage.",
                grantor_name, issuer_name, secured_party_name
            );
            return Ok((0, Vec::new()));
        }

        // Check if there's actual collateral content beyond entity names
        let has_collateral_content = merged_package.pledged_securities.is_some()
            || merged_package.article_9_collateral.accounts.included
            || merged_package.article_9_collateral.inventory.included
            || merged_package.article_9_collateral.equipment.included
            || merged_package
                .article_9_collateral
                .investment_property
                .included
            || merged_package
                .article_9_collateral
                .general_intangibles
                .included
            || merged_package.article_9_collateral.chattel_paper.included
            || merged_package.article_9_collateral.documents.included
            || merged_package.article_9_collateral.goods.included
            || merged_package.article_9_collateral.instruments.included
            || merged_package
                .article_9_collateral
                .books_and_records
                .included
            || merged_package.article_9_collateral.fixtures.included
            || merged_package
                .article_9_collateral
                .letter_of_credit_rights
                .included
            || merged_package
                .article_9_collateral
                .deposit_accounts
                .included
            || merged_package
                .article_9_collateral
                .intellectual_property
                .included
            || merged_package
                .article_9_collateral
                .commercial_tort_claims
                .included
            || merged_package
                .cash_collateral
                .as_ref()
                .map(|cc| cc.included)
                .unwrap_or(false)
            || merged_package
                .real_property_collateral
                .as_ref()
                .map(|rp| rp.included)
                .unwrap_or(false);

        if !has_collateral_content {
            warn!(
                "⚠️  Collateral package has entity names but no actual collateral content. Skipping storage."
            );
            return Ok((0, Vec::new()));
        }

        // Fuzzy match grantor and secured party names
        let grantor_match = CollateralEntityMatcher::match_entity(
            merged_package.grantor_name.as_deref().unwrap_or(""),
            "grantor",
        );
        let secured_party_match = CollateralEntityMatcher::match_entity(
            merged_package.secured_party_name.as_deref().unwrap_or(""),
            "secured_party",
        );

        info!(
            "Entity matching: grantor='{}' → '{}' (confidence: {:.2}), secured_party='{}' → '{}' (confidence: {:.2})",
            merged_package.grantor_name.as_deref().unwrap_or("None"),
            grantor_match.normalized_name,
            grantor_match.confidence,
            merged_package.secured_party_name.as_deref().unwrap_or("None"),
            secured_party_match.normalized_name,
            secured_party_match.confidence
        );

        // Extract and store individual collateral items as the main collateral records
        let collateral_items = CollateralItemExtractor::extract_items(
            &document_id.to_string(),
            user_id,
            &grantor_match.normalized_name,
            &secured_party_match.normalized_name,
            &merged_package,
        );

        if collateral_items.is_empty() {
            warn!(
                "No collateral items extracted for document {}. This may be expected for non-Security Agreement documents.",
                document_id
            );
            return Ok((0, Vec::new()));
        }

        info!(
            "Storing {} individual collateral items in unified collateral table",
            collateral_items.len()
        );

        let item_count = self
            .store_collateral_items_as_main_records(
                &collateral_items,
                &merged_package,
                &grantor_match,
                &secured_party_match,
                document_id,
                user_id,
            )
            .await?;

        info!(
            "Successfully stored {} collateral items for document {}",
            item_count, document_id
        );

        Ok((item_count, collateral_items))
    }

    /// Store individual collateral items as main collateral records
    ///
    /// Stores individual collateral items directly in the main collaterals table,
    /// each with complete metadata for double pledge detection and analysis.
    ///
    /// # Arguments
    /// * `collateral_items` - Vector of collateral items to store
    /// * `original_package` - The original collateral package for reference
    /// * `grantor_match` - Grantor entity matching result
    /// * `secured_party_match` - Secured party entity matching result
    /// * `document_id` - Source document ID
    /// * `user_id` - User ID
    ///
    /// # Returns
    /// Number of collateral items stored
    pub async fn store_collateral_items_as_main_records(
        &self,
        collateral_items: &[CollateralItem],
        original_package: &CollateralPackage,
        grantor_match: &EntityMatch,
        secured_party_match: &EntityMatch,
        document_id: &Uuid,
        user_id: &str,
    ) -> Result<usize, AppError> {
        if collateral_items.is_empty() {
            return Ok(0);
        }

        info!(
            "Storing {} collateral items as main records in collateral table",
            collateral_items.len()
        );

        let now = Utc::now();

        // Batch insert all items as main collateral records
        for item in collateral_items {
            // Serialize the original package for reference
            let package_json = serde_json::to_string(original_package).unwrap_or_else(|e| {
                error!("Failed to serialize collateral package: {}", e);
                "{}".to_string()
            });

            // Create record with item data + all metadata from original collateral record
            let record = serde_json::json!({
                // Core item data
                "name": item.name,
                "collateral_type": item.r#type,
                "description": item.description,
                "address": item.address,

                // Document and user context
                "document_id": document_id.to_string(),
                "user_id": user_id,

                // Entity information
                "grantor_name": original_package.grantor_name,
                "secured_party_name": original_package.secured_party_name,
                "normalized_grantor": grantor_match.normalized_name,
                "normalized_secured_party": secured_party_match.normalized_name,
                "match_confidence_score": (grantor_match.confidence + secured_party_match.confidence) / 2.0,
                "match_method": format!("{}/{}", grantor_match.match_method, secured_party_match.match_method),

                // Collateral flags (computed from original package)
                "has_pledged_securities": original_package.pledged_securities.is_some(),
                "has_article_9_collateral": true, // Always present in schema
                "has_real_property": original_package.real_property_collateral.is_some(),
                "perfection_required": original_package.perfection_requirements.as_ref().map(|pr| pr.ucc_filing_required).unwrap_or(false),

                // Reference to original package (for backward compatibility)
                "collateral_package": package_json,

                // Metadata
                "extraction_result_index": 0, // Individual items from merged package
                "created_at": now.to_rfc3339(),
                "updated_at": now.to_rfc3339(),

                // Additional metadata from item
                "metadata": item.metadata
            });

            let collateral_id = Uuid::new_v4();

            self.db
                .query("CREATE type::thing('collaterals', $id) CONTENT $record")
                .bind(("id", collateral_id.to_string()))
                .bind(("record", record))
                .await
                .map_err(|e| {
                    error!("Failed to store collateral item {}: {}", collateral_id, e);
                    AppError::InternalError(format!("Collateral item storage failed: {}", e))
                })?;
        }

        info!(
            "Successfully stored {} collateral items as main records",
            collateral_items.len()
        );

        Ok(collateral_items.len())
    }

    /// Query collateral items from unified collateral table with filtering
    ///
    /// Now queries the main collaterals table which stores individual items
    /// with complete metadata for double pledge detection.
    ///
    /// # Arguments
    /// * `query` - CollateralItemQuery with filters
    ///
    /// # Returns
    /// Tuple of (collateral item records, total count)
    pub async fn query_collateral_items_from_table(
        &self,
        query: &crate::models::collateral_item::CollateralItemQuery,
    ) -> Result<(Vec<CollateralItem>, usize), AppError> {
        info!(
            "Querying collateral items from unified collateral table with filters: {:?}",
            query
        );

        // Build the query with filters
        // Use meta::id(id) to convert Thing ID to string for JSON serialization
        let mut sql = "SELECT
            <string>meta::id(id) as id,
            name, collateral_type, description, address, document_id, user_id,
            grantor_name, secured_party_name, normalized_grantor, normalized_secured_party,
            match_confidence_score, match_method, has_pledged_securities,
            has_article_9_collateral, has_real_property, perfection_required,
            collateral_package, extraction_result_index, created_at, updated_at, metadata
            FROM collaterals"
            .to_string();
        let mut conditions = Vec::new();

        if let Some(doc_id) = &query.document_id {
            conditions.push(format!("document_id = '{}'", doc_id));
        }

        if let Some(grantor) = &query.grantor_name {
            conditions.push(format!("grantor_name ~ '{}'", grantor));
        }

        if let Some(secured_party) = &query.secured_party_name {
            conditions.push(format!("secured_party_name ~ '{}'", secured_party));
        }

        if let Some(item_type) = &query.r#type {
            conditions.push(format!("collateral_type = '{}'", item_type));
        }

        if let Some(search) = &query.search {
            conditions.push(format!(
                "(name ~ '{}') OR (description ~ '{}')",
                search, search
            ));
        }

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        sql.push_str(" ORDER BY created_at DESC");

        // Add pagination
        if query.limit > 0 {
            sql.push_str(&format!(" LIMIT {}", query.limit));
        }

        if query.offset > 0 {
            sql.push_str(&format!(" START {}", query.offset));
        }

        debug!("Executing unified collateral items query: {}", sql);

        let mut result = self.db.query(&sql).await.map_err(|e| {
            error!("Failed to query unified collateral table: {}", e);
            AppError::InternalError(format!("Collateral items query failed: {}", e))
        })?;

        // Parse results into CollateralItem format
        let raw_records: Vec<serde_json::Value> = result.take(0).map_err(|e| {
            error!("Failed to take collateral records from result: {}", e);
            AppError::InternalError(format!("Failed to extract collateral records: {}", e))
        })?;

        let mut items = Vec::new();
        for record in raw_records {
            // SurrealDB returns Thing records - the id is available as a field
            // Extract id - SurrealDB returns it as a string in the "id" field
            let id = record
                .get("id")
                .and_then(|v| {
                    // Handle both string IDs and Thing objects
                    if let Some(s) = v.as_str() {
                        Some(s.to_string())
                    } else if let Some(obj) = v.as_object() {
                        // If it's a Thing object, extract the ID part
                        obj.get("id")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| {
                    // Fallback: try to find any field that looks like an ID
                    if let Some(obj) = record.as_object() {
                        for (key, _) in obj {
                            if key.starts_with("collaterals:") {
                                return key.clone();
                            }
                        }
                    }
                    uuid::Uuid::new_v4().to_string()
                });

            // Build CollateralItem from the record
            // Map collateral_type to type for CollateralItem
            let item = CollateralItem {
                id,
                document_id: record
                    .get("document_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                user_id: record
                    .get("user_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                grantor_name: record
                    .get("normalized_grantor")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                secured_party_name: record
                    .get("normalized_secured_party")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                name: record
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                address: record
                    .get("address")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                r#type: record
                    .get("collateral_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                description: record
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                metadata: record.get("metadata").cloned(),
                created_at: record
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                updated_at: record
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            };
            items.push(item);
        }

        // Get total count for pagination
        let count_sql = if !conditions.is_empty() {
            format!(
                "SELECT count() FROM collaterals WHERE {}",
                conditions.join(" AND ")
            )
        } else {
            "SELECT count() FROM collaterals".to_string()
        };

        let mut count_result = self.db.query(&count_sql).await.map_err(|e| {
            error!("Failed to get collateral items count: {}", e);
            AppError::InternalError(format!("Collateral items count failed: {}", e))
        })?;

        let total: Option<usize> = count_result.take(0).map_err(|e| {
            error!("Failed to take collateral items count: {}", e);
            AppError::InternalError(format!("Failed to extract count: {}", e))
        })?;

        let total_count = total.unwrap_or(0);

        debug!(
            "Retrieved {} collateral items (total: {}) with filters",
            items.len(),
            total_count
        );

        Ok((items, total_count))
    }

    /// Store credit agreements in dedicated table
    ///
    /// Extracts credit agreement packages from extraction results, merges them across sections,
    /// and stores the merged package in the credit_agreements table.
    ///
    /// # Arguments
    /// * `document_id` - Document UUID
    /// * `user_id` - User ID for multi-tenant filtering
    /// * `extraction_results` - Extraction results from all document sections
    ///
    /// # Returns
    /// Number of credit agreements stored (0 or 1)
    pub async fn store_credit_agreements(
        &self,
        document_id: &Uuid,
        user_id: &str,
        extraction_results: &[ExtractionResult],
    ) -> Result<usize, AppError> {
        info!(
            "Storing credit agreements for document {} in dedicated table",
            document_id
        );

        // Collect all credit agreement packages from extraction results
        info!(
            "Collecting credit agreement packages from {} extraction results",
            extraction_results.len()
        );
        let mut all_packages: Vec<CreditAgreementPackage> = Vec::new();

        // Extract credit agreement packages from additional_fields.credit_agreement
        for (result_idx, extraction_result) in extraction_results.iter().enumerate() {
            if let Some(credit_agreement_value) =
                extraction_result.extraction.get("credit_agreement")
            {
                info!(
                    "Found credit_agreement in extraction result {} for document {}",
                    result_idx, document_id
                );

                // Parse as CreditAgreementPackage
                let credit_agreement_package: CreditAgreementPackage =
                    serde_json::from_value(credit_agreement_value.clone()).map_err(|e| {
                        error!("Failed to parse credit agreement package: {}", e);
                        warn!(
                            "Credit agreement value that failed to parse: {}",
                            serde_json::to_string_pretty(credit_agreement_value)
                                .unwrap_or_else(|_| "Unable to serialize".to_string())
                        );
                        AppError::InternalError(format!("Credit agreement parsing failed: {}", e))
                    })?;

                info!(
                    "📋 Section {} credit agreement: borrower='{}', lender='{}', originator='{}', investor='{}', facility_amount={:?}, interest_rate='{}', maturity_date='{}', has_covenants={}, events_of_default={}, governing_law='{}'",
                    result_idx,
                    credit_agreement_package.credit_agreement.borrower.as_deref().unwrap_or("None"),
                    credit_agreement_package.credit_agreement.lender.as_deref().unwrap_or("None"),
                    credit_agreement_package.credit_agreement.originator.as_deref().unwrap_or("None"),
                    credit_agreement_package.credit_agreement.investor.as_deref().unwrap_or("None"),
                    credit_agreement_package.credit_agreement.facility_amount,
                    credit_agreement_package.credit_agreement.interest_rate.as_deref().unwrap_or("None"),
                    credit_agreement_package.credit_agreement.maturity_date.as_deref().unwrap_or("None"),
                    credit_agreement_package.credit_agreement.covenants.is_some(),
                    credit_agreement_package.credit_agreement.events_of_default.len(),
                    credit_agreement_package.credit_agreement.governing_law.as_deref().unwrap_or("None")
                );

                all_packages.push(credit_agreement_package);
            }
        }

        // Check if any packages were found
        if all_packages.is_empty() {
            warn!(
                "No credit agreement packages found for document {}. This may be expected for non-Credit Agreement documents.",
                document_id
            );
            return Ok(0);
        }

        // Merge packages from multiple sections
        info!(
            "Merging {} credit agreement packages from different sections",
            all_packages.len()
        );
        let merged_package = Self::merge_credit_agreement_packages(all_packages);

        info!("✅ MERGED Credit Agreement Package:");
        info!(
            "   Parties: borrower='{}', lender='{}', originator='{}', investor='{}'",
            merged_package
                .credit_agreement
                .borrower
                .as_deref()
                .unwrap_or("None"),
            merged_package
                .credit_agreement
                .lender
                .as_deref()
                .unwrap_or("None"),
            merged_package
                .credit_agreement
                .originator
                .as_deref()
                .unwrap_or("None"),
            merged_package
                .credit_agreement
                .investor
                .as_deref()
                .unwrap_or("None")
        );
        info!(
            "   Financial: facility_amount={:?}, interest_rate='{}', maturity_date='{}'",
            merged_package.credit_agreement.facility_amount,
            merged_package
                .credit_agreement
                .interest_rate
                .as_deref()
                .unwrap_or("None"),
            merged_package
                .credit_agreement
                .maturity_date
                .as_deref()
                .unwrap_or("None")
        );
        info!(
            "   Legal: governing_law='{}', has_covenants={}, events_of_default={}",
            merged_package
                .credit_agreement
                .governing_law
                .as_deref()
                .unwrap_or("None"),
            merged_package.credit_agreement.covenants.is_some(),
            merged_package.credit_agreement.events_of_default.len()
        );

        // Validate - skip if no meaningful data (avoid template hallucinations)
        let has_meaningful_data = merged_package.credit_agreement.facility_amount.is_some()
            || merged_package
                .credit_agreement
                .interest_rate
                .as_ref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            || merged_package
                .credit_agreement
                .maturity_date
                .as_ref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);

        if !has_meaningful_data {
            warn!("Credit agreement package has no meaningful data. Skipping storage.");
            return Ok(0);
        }

        // Store in credit_agreements table
        let now = Utc::now();
        let credit_agreement_id = Uuid::new_v4();

        let record = serde_json::json!({
            "document_id": document_id.to_string(),
            "user_id": user_id,
            "doc_type": merged_package.doc_type,
            "borrower": merged_package.credit_agreement.borrower,
            "lender": merged_package.credit_agreement.lender,
            "originator": merged_package.credit_agreement.originator,
            "investor": merged_package.credit_agreement.investor,
            "facility_amount": merged_package.credit_agreement.facility_amount,
            "interest_rate": merged_package.credit_agreement.interest_rate,
            "maturity_date": merged_package.credit_agreement.maturity_date,
            "covenants_summary": serde_json::to_value(&merged_package.credit_agreement.covenants).ok(),
            "events_of_default": merged_package.credit_agreement.events_of_default,
            "governing_law": merged_package.credit_agreement.governing_law,
            "amendment_mechanics": merged_package.credit_agreement.amendment_mechanics,
            "linked_documents": merged_package.linked_documents,
            "escalations": merged_package.escalations,
            "credit_agreement_package": serde_json::to_value(&merged_package).ok(),
            "created_at": now.to_rfc3339(),
            "updated_at": now.to_rfc3339(),
        });

        let sql = format!(
            "CREATE credit_agreements:{} CONTENT $record",
            credit_agreement_id
        );

        info!("Storing credit agreement with ID: {}", credit_agreement_id);

        self.db
            .query(sql)
            .bind(("record", record))
            .await
            .map_err(|e| {
                error!(
                    "Failed to store credit agreement {}: {}",
                    credit_agreement_id, e
                );
                AppError::InternalError(format!("Credit agreement storage failed: {}", e))
            })?;

        info!(
            "Successfully stored 1 credit agreement for document {}",
            document_id
        );

        Ok(1)
    }

    /// Merge multiple credit agreement packages from different document sections
    ///
    /// Merge strategy:
    /// - Primitives: Use first non-empty value
    /// - Numbers: Use first Some value
    /// - Arrays: Concatenate and deduplicate
    ///
    /// # Arguments
    /// * `packages` - Vector of credit agreement packages to merge
    ///
    /// # Returns
    /// Merged credit agreement package
    fn merge_credit_agreement_packages(
        packages: Vec<CreditAgreementPackage>,
    ) -> CreditAgreementPackage {
        if packages.is_empty() {
            panic!("Cannot merge empty packages list");
        }

        if packages.len() == 1 {
            return packages.into_iter().next().unwrap();
        }

        info!("Merging {} credit agreement packages", packages.len());

        let mut merged = packages[0].clone();

        for package in packages.iter().skip(1) {
            // Merge doc_type (use first non-empty)
            if merged
                .doc_type
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .doc_type
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.doc_type = package.doc_type.clone();
            }

            // Merge borrower (use first non-empty)
            if merged
                .credit_agreement
                .borrower
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .borrower
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.borrower = package.credit_agreement.borrower.clone();
            }

            // Merge lender (use first non-empty)
            if merged
                .credit_agreement
                .lender
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .lender
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.lender = package.credit_agreement.lender.clone();
            }

            // Merge originator (use first non-empty)
            if merged
                .credit_agreement
                .originator
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .originator
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.originator = package.credit_agreement.originator.clone();
            }

            // Merge investor (use first non-empty)
            if merged
                .credit_agreement
                .investor
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .investor
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.investor = package.credit_agreement.investor.clone();
            }

            // Merge facility_amount (use first Some)
            if merged.credit_agreement.facility_amount.is_none() {
                merged.credit_agreement.facility_amount = package.credit_agreement.facility_amount;
            }

            // Merge interest_rate (use first non-empty)
            if merged
                .credit_agreement
                .interest_rate
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .interest_rate
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.interest_rate =
                    package.credit_agreement.interest_rate.clone();
            }

            // Merge maturity_date (use first non-empty)
            if merged
                .credit_agreement
                .maturity_date
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .maturity_date
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.maturity_date =
                    package.credit_agreement.maturity_date.clone();
            }

            // Merge covenants summary (use first non-None)
            if merged.credit_agreement.covenants.is_none() {
                merged.credit_agreement.covenants = package.credit_agreement.covenants.clone();
            }

            // Merge events_of_default (concatenate and deduplicate)
            for event in &package.credit_agreement.events_of_default {
                if !event.trim().is_empty()
                    && !merged.credit_agreement.events_of_default.contains(event)
                {
                    merged
                        .credit_agreement
                        .events_of_default
                        .push(event.clone());
                }
            }

            // Merge governing_law (use first non-empty)
            if merged
                .credit_agreement
                .governing_law
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .governing_law
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.governing_law =
                    package.credit_agreement.governing_law.clone();
            }

            // Merge amendment_mechanics (use first non-empty)
            if merged
                .credit_agreement
                .amendment_mechanics
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
                && package
                    .credit_agreement
                    .amendment_mechanics
                    .as_ref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                merged.credit_agreement.amendment_mechanics =
                    package.credit_agreement.amendment_mechanics.clone();
            }

            // Merge linked_documents (concatenate and deduplicate)
            for doc in &package.linked_documents {
                if !doc.trim().is_empty() && !merged.linked_documents.contains(doc) {
                    merged.linked_documents.push(doc.clone());
                }
            }

            // Merge escalations (concatenate)
            merged.escalations.extend(package.escalations.clone());
        }

        info!("Merge complete");
        merged
    }

    /// Query collaterals from unified table with filtering
    ///
    /// Now returns individual collateral items (not packages) from the unified collaterals table.
    /// Supports filtering by document_id, grantor_name, secured_party_name,
    /// collateral type flags, and full-text search.
    ///
    /// # Arguments
    /// * `query` - CollateralQuery with filters
    ///
    /// # Returns
    /// Tuple of (collateral item records as JSON, total count)
    pub async fn query_collaterals_from_table(
        &self,
        query: &CollateralQuery,
    ) -> Result<(Vec<serde_json::Value>, usize), AppError> {
        info!(
            "Querying collaterals from dedicated table with filters: {:?}",
            query
        );

        // Query the unified collaterals table for individual items
        debug!("Querying unified collaterals table for individual items");

        // Build conditions for filtering
        let mut conditions = Vec::new();

        if let Some(doc_id) = &query.document_id {
            conditions.push(format!("document_id = '{}'", doc_id));
        }

        if let Some(grantor) = &query.grantor_name {
            conditions.push(format!("grantor_name ~ '{}'", grantor));
        }

        if let Some(secured_party) = &query.secured_party_name {
            conditions.push(format!("secured_party_name ~ '{}'", secured_party));
        }

        if let Some(has_pledged) = query.has_pledged_securities {
            conditions.push(format!("has_pledged_securities = {}", has_pledged));
        }

        if let Some(has_article_9) = query.has_article_9 {
            conditions.push(format!("has_article_9_collateral = {}", has_article_9));
        }

        if let Some(has_real_property) = query.has_real_property {
            conditions.push(format!("has_real_property = {}", has_real_property));
        }

        if let Some(search) = &query.search {
            conditions.push(format!("(name ~ '{}') OR (description ~ '{}') OR (grantor_name ~ '{}') OR (secured_party_name ~ '{}')", search, search, search, search));
        }

        // Build the SELECT query
        // Use meta::id(id) to convert Thing ID to string for JSON serialization
        let mut sql = "SELECT
            <string>meta::id(id) as id,
            name, collateral_type, description, address, document_id, user_id,
            grantor_name, secured_party_name, normalized_grantor, normalized_secured_party,
            match_confidence_score, match_method, has_pledged_securities,
            has_article_9_collateral, has_real_property, perfection_required,
            collateral_package, extraction_result_index, created_at, updated_at, metadata
            FROM collaterals"
            .to_string();

        if !conditions.is_empty() {
            sql.push_str(" WHERE ");
            sql.push_str(&conditions.join(" AND "));
        }

        sql.push_str(" ORDER BY created_at DESC");

        // Add pagination
        if query.limit > 0 {
            sql.push_str(&format!(" LIMIT {}", query.limit));
        }

        if query.offset > 0 {
            sql.push_str(&format!(" START {}", query.offset));
        }

        debug!("Executing collateral query: {}", sql);

        let mut result = self.db.query(&sql).await.map_err(|e| {
            error!("Failed to query collaterals table: {}", e);
            AppError::InternalError(format!("Collateral query failed: {}", e))
        })?;

        // Parse results - now id is a string, so it should serialize properly
        let raw_records: Vec<serde_json::Value> = result.take(0).map_err(|e| {
            error!("Failed to take collateral records from result: {}", e);
            AppError::InternalError(format!("Failed to extract collateral records: {}", e))
        })?;

        debug!(
            "Retrieved {} collateral items from database",
            raw_records.len()
        );

        // Debug: Log first record structure if available
        if let Some(first_record) = raw_records.first() {
            if let Ok(pretty) = serde_json::to_string_pretty(first_record) {
                debug!("First collateral record structure:\n{}", pretty);
            }
        }

        // Get total count for pagination
        let count_sql = if !conditions.is_empty() {
            format!(
                "SELECT count() FROM collaterals WHERE {}",
                conditions.join(" AND ")
            )
        } else {
            "SELECT count() FROM collaterals".to_string()
        };

        debug!("Executing collateral count query: {}", count_sql);

        let mut count_result = self.db.query(&count_sql).await.map_err(|e| {
            error!("Failed to get collateral count: {}", e);
            AppError::InternalError(format!("Collateral count failed: {}", e))
        })?;

        // For count queries, we need to handle the scalar result differently
        // SurrealDB returns count() as a single value in a result set
        let count_records: Vec<serde_json::Value> = count_result.take(0).map_err(|e| {
            error!("Failed to take collateral count result: {}", e);
            AppError::InternalError(format!("Failed to extract count result: {}", e))
        })?;

        let total: Option<usize> = count_records
            .first()
            .and_then(|v| v.as_u64())
            .map(|v| v as usize);

        let total_count = total.unwrap_or(0);

        debug!(
            "Returning {} collateral items (total: {}) with filters",
            raw_records.len(),
            total_count
        );

        Ok((raw_records, total_count))
    }

    /// Initialize collateral table indexes for efficient querying
    pub async fn initialize_collateral_indexes(&self) -> Result<(), AppError> {
        info!("Creating indexes for collaterals table");

        // Index on document_id for per-document queries
        self.db
            .query("DEFINE INDEX IF NOT EXISTS collateral_document_idx ON TABLE collaterals FIELDS document_id")
            .await
            .map_err(|e| {
                error!("Failed to create collateral_document_idx: {}", e);
                AppError::InternalError(format!("Index creation failed: {}", e))
            })?;

        // Index on user_id for multi-tenant filtering
        self.db
            .query("DEFINE INDEX IF NOT EXISTS collateral_user_idx ON TABLE collaterals FIELDS user_id")
            .await
            .map_err(|e| {
                error!("Failed to create collateral_user_idx: {}", e);
                AppError::InternalError(format!("Index creation failed: {}", e))
            })?;

        // Index on normalized_grantor for entity matching queries
        self.db
            .query("DEFINE INDEX IF NOT EXISTS collateral_grantor_idx ON TABLE collaterals FIELDS normalized_grantor")
            .await
            .map_err(|e| {
                error!("Failed to create collateral_grantor_idx: {}", e);
                AppError::InternalError(format!("Index creation failed: {}", e))
            })?;

        // Index on normalized_secured_party for entity matching queries
        self.db
            .query("DEFINE INDEX IF NOT EXISTS collateral_secured_party_idx ON TABLE collaterals FIELDS normalized_secured_party")
            .await
            .map_err(|e| {
                error!("Failed to create collateral_secured_party_idx: {}", e);
                AppError::InternalError(format!("Index creation failed: {}", e))
            })?;

        info!("Successfully created collateral table indexes");
        Ok(())
    }
}
