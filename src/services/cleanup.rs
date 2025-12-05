use crate::{
    error::AppError,
    models::pipeline::PipelineStatus,
    services::{
        document_db::{DocumentDbService, DocumentRecord},
        s3::S3Service,
    },
};
use chrono::{Duration, Utc};
use std::sync::Arc;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Configuration for the cleanup service
#[derive(Debug, Clone)]
pub struct CleanupConfig {
    /// Whether cleanup is enabled
    pub enabled: bool,
    /// Documents stuck in processing for more than this many hours are marked as failed
    pub stuck_threshold_hours: i64,
    /// Failed documents older than this many days are archived
    pub failed_retention_days: i64,
    /// How often to run cleanup (in minutes)
    pub cleanup_interval_minutes: u64,
}

impl Default for CleanupConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            stuck_threshold_hours: 2,
            failed_retention_days: 30,
            cleanup_interval_minutes: 30,
        }
    }
}

impl CleanupConfig {
    pub fn from_env() -> Self {
        Self {
            enabled: std::env::var("CLEANUP_ENABLED")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(true),
            stuck_threshold_hours: std::env::var("CLEANUP_STUCK_THRESHOLD_HOURS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(2),
            failed_retention_days: std::env::var("CLEANUP_FAILED_RETENTION_DAYS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),
            cleanup_interval_minutes: std::env::var("CLEANUP_INTERVAL_MINUTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(30),
        }
    }
}

/// Service for automatically cleaning up stuck and failed documents
pub struct CleanupService {
    db: Arc<DocumentDbService>,
    s3: Arc<S3Service>,
    config: CleanupConfig,
}

impl CleanupService {
    /// Create a new cleanup service
    pub fn new(db: Arc<DocumentDbService>, s3: Arc<S3Service>, config: CleanupConfig) -> Self {
        info!(
            "Initializing CleanupService: stuck_threshold={}h, failed_retention={}d, interval={}m",
            config.stuck_threshold_hours,
            config.failed_retention_days,
            config.cleanup_interval_minutes
        );
        Self { db, s3, config }
    }

    /// Start the cleanup loop (runs indefinitely)
    pub async fn start_cleanup_loop(self: Arc<Self>) {
        let interval_secs = self.config.cleanup_interval_minutes * 60;
        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(interval_secs));

        info!(
            "Starting cleanup loop (interval: {} minutes)",
            self.config.cleanup_interval_minutes
        );

        loop {
            interval.tick().await;

            info!("Running scheduled cleanup...");

            // Cleanup invalid documents (without user_id)
            match self.cleanup_invalid_documents().await {
                Ok(count) => {
                    if count > 0 {
                        info!("Cleaned up {} invalid documents", count);
                    }
                }
                Err(e) => error!("Failed to cleanup invalid documents: {}", e),
            }

            // Detect and cleanup stuck documents
            match self.detect_stuck_documents().await {
                Ok(stuck) => {
                    info!("Found {} stuck documents", stuck.len());
                    for doc in stuck {
                        if let Err(e) = self.cleanup_stuck_document(&doc).await {
                            error!("Failed to cleanup document {}: {}", doc.id, e);
                        }
                    }
                }
                Err(e) => error!("Failed to detect stuck documents: {}", e),
            }

            // Archive old failed documents
            match self.archive_old_failed_documents().await {
                Ok(count) => {
                    if count > 0 {
                        info!("Archived {} old failed documents", count);
                    }
                }
                Err(e) => error!("Failed to archive documents: {}", e),
            }

            // Cleanup orphaned embeddings
            match self.cleanup_orphaned_embeddings().await {
                Ok(count) => {
                    if count > 0 {
                        info!("Cleaned {} orphaned embedding sets", count);
                    }
                }
                Err(e) => error!("Failed to cleanup embeddings: {}", e),
            }
        }
    }

    /// Detect documents stuck in processing states
    async fn detect_stuck_documents(&self) -> Result<Vec<DocumentRecord>, AppError> {
        let threshold = Utc::now() - Duration::hours(self.config.stuck_threshold_hours);

        debug!(
            "Detecting stuck documents (threshold: {})",
            threshold.to_rfc3339()
        );

        let processing_states = [
            PipelineStatus::OcrProcessing,
            PipelineStatus::Sectioning,
            PipelineStatus::Extracting,
            PipelineStatus::Validating,
            PipelineStatus::Inserting,
        ];

        let mut stuck = Vec::new();

        for status in processing_states {
            let docs = self.db.get_documents_by_status(status).await?;
            for doc in docs {
                if doc.updated_at < threshold {
                    debug!(
                        "Document {} is stuck in '{}' (last updated: {})",
                        doc.id,
                        doc.status,
                        doc.updated_at.to_rfc3339()
                    );
                    stuck.push(doc);
                }
            }
        }

        Ok(stuck)
    }

    /// Mark a stuck document as failed
    async fn cleanup_stuck_document(&self, doc: &DocumentRecord) -> Result<(), AppError> {
        let _doc_id = Uuid::parse_str(&doc.id)
            .map_err(|e| AppError::InternalError(format!("Invalid document ID: {}", e)))?;

        let error_msg = format!(
            "Document stuck in '{}' status for more than {} hours. Last updated: {}",
            doc.status,
            self.config.stuck_threshold_hours,
            doc.updated_at.to_rfc3339()
        );

        warn!(
            "Marking stuck document {} as failed (user: {}): {}",
            doc.id, doc.user_email, error_msg
        );

        self.db
            .record_error(&_doc_id, error_msg, PipelineStatus::Failed)
            .await?;

        Ok(())
    }

    /// Archive failed documents older than retention period
    async fn archive_old_failed_documents(&self) -> Result<usize, AppError> {
        let threshold = Utc::now() - Duration::days(self.config.failed_retention_days);

        debug!(
            "Archiving failed documents older than {}",
            threshold.to_rfc3339()
        );

        let failed_docs = self
            .db
            .get_documents_by_status(PipelineStatus::Failed)
            .await?;

        let mut archived = 0;

        for doc in failed_docs {
            if doc.updated_at < threshold {
                let _doc_id = Uuid::parse_str(&doc.id)
                    .map_err(|e| AppError::InternalError(format!("Invalid document ID: {}", e)))?;

                info!(
                    "Archiving failed document {} (failed {} days ago, user: {})",
                    doc.id,
                    (Utc::now() - doc.updated_at).num_days(),
                    doc.user_email
                );

                // Delete embeddings to save space
                match self.db.delete_embeddings(&doc.id).await {
                    Ok(count) => debug!("Deleted {} embeddings for document {}", count, doc.id),
                    Err(e) => warn!("Failed to delete embeddings for {}: {}", doc.id, e),
                }

                // Note: We don't have an Archived status in the current enum,
                // so we just leave it as Failed but we've cleaned up the embeddings.
                // In a future enhancement, we could add an Archived status.

                archived += 1;
            }
        }

        Ok(archived)
    }

    /// Clean up orphaned embeddings (embeddings for non-existent documents)
    async fn cleanup_orphaned_embeddings(&self) -> Result<usize, AppError> {
        debug!("Checking for orphaned embeddings");

        // Query all document_ids from embeddings table and deduplicate in Rust
        let query = "SELECT document_id FROM documents_embeddings GROUP ALL";
        let mut result = self.db.get_db_client().query(query).await.map_err(|e| {
            error!("Failed to query embeddings: {}", e);
            AppError::InternalError(format!("Embedding query failed: {}", e))
        })?;

        #[derive(Debug, serde::Deserialize)]
        struct EmbeddingDocId {
            document_id: String,
        }

        let embedding_doc_ids: Vec<EmbeddingDocId> = result.take(0).unwrap_or_default();

        // Deduplicate document IDs
        let mut unique_doc_ids = std::collections::HashSet::new();
        for doc_id_record in &embedding_doc_ids {
            unique_doc_ids.insert(doc_id_record.document_id.clone());
        }

        let mut cleaned = 0;

        for doc_id_str in unique_doc_ids {
            // Check if document exists
            let doc_id = match Uuid::parse_str(&doc_id_str) {
                Ok(id) => id,
                Err(_) => {
                    warn!("Invalid document ID in embeddings: {}", doc_id_str);
                    continue;
                }
            };

            match self.db.get_document(&doc_id).await {
                Ok(Some(_)) => {
                    // Document exists, keep embeddings
                    continue;
                }
                Ok(None) => {
                    // Document doesn't exist, delete embeddings
                    info!("Deleting orphaned embeddings for document {}", doc_id);
                    match self.db.delete_embeddings(&doc_id_str).await {
                        Ok(count) => {
                            debug!("Deleted {} orphaned embeddings", count);
                            cleaned += 1;
                        }
                        Err(e) => {
                            error!("Failed to delete orphaned embeddings: {}", e);
                        }
                    }
                }
                Err(e) => {
                    error!("Failed to check document {}: {}", doc_id, e);
                }
            }
        }

        Ok(cleaned)
    }

    /// Cleanup invalid documents (documents without user_id)
    /// Deletes from both S3 and database
    pub async fn cleanup_invalid_documents(&self) -> Result<usize, AppError> {
        info!("Starting cleanup of invalid documents (without user_id)");

        // Find all documents without user_id
        let invalid_docs = self.db.find_documents_without_user_id().await?;

        if invalid_docs.is_empty() {
            debug!("No invalid documents found");
            return Ok(0);
        }

        info!("Found {} invalid documents to delete", invalid_docs.len());

        let mut deleted_count = 0;

        for (doc_id_str, s3_key) in invalid_docs {
            let doc_id = match Uuid::parse_str(&doc_id_str) {
                Ok(id) => id,
                Err(e) => {
                    error!("Invalid document ID '{}': {}", doc_id_str, e);
                    continue;
                }
            };

            info!("Deleting invalid document: {} (S3 key: {})", doc_id, s3_key);

            // Delete from S3 first
            match self.s3.delete_object(&s3_key).await {
                Ok(_) => {
                    debug!("Deleted S3 object: {}", s3_key);
                }
                Err(e) => {
                    warn!(
                        "Failed to delete S3 object '{}': {} (continuing with DB deletion)",
                        s3_key, e
                    );
                    // Continue even if S3 deletion fails - we still want to clean up the DB
                }
            }

            // Delete embeddings
            match self.db.delete_embeddings(&doc_id_str).await {
                Ok(count) => {
                    if count > 0 {
                        debug!("Deleted {} embeddings for document {}", count, doc_id);
                    }
                }
                Err(e) => {
                    warn!("Failed to delete embeddings for document {}: {}", doc_id, e);
                }
            }

            // Delete from database
            match self.db.delete_document(&doc_id).await {
                Ok(_) => {
                    info!("Successfully deleted invalid document: {}", doc_id);
                    deleted_count += 1;
                }
                Err(e) => {
                    error!("Failed to delete document {} from database: {}", doc_id, e);
                }
            }
        }

        info!(
            "Cleanup complete: deleted {} invalid documents",
            deleted_count
        );
        Ok(deleted_count)
    }
}
