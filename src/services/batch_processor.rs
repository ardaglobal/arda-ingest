use crate::{
    error::AppError, models::document_types::DocumentType,
    services::orchestrator::PipelineOrchestrator,
};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Batch processor manages concurrent document processing with bounded parallelism
///
/// Coordinates multiple document pipelines running in parallel while respecting
/// system resource limits through semaphore-based concurrency control.
#[derive(Clone)]
pub struct BatchProcessor {
    orchestrator: PipelineOrchestrator,
    /// Semaphore to limit concurrent document processing
    concurrency_limiter: Arc<Semaphore>,
    /// Maximum number of concurrent documents
    max_concurrency: usize,
}

/// Document to be processed in a batch
#[derive(Debug, Clone)]
pub struct BatchDocument {
    pub document_id: Uuid,
    pub file_bytes: Vec<u8>,
    #[allow(dead_code)]
    pub document_type: Option<DocumentType>,
    pub filename: String,
    pub originator_id: Option<Uuid>,
}

impl BatchProcessor {
    /// Create a new batch processor with specified concurrency limit
    pub fn new(orchestrator: PipelineOrchestrator, max_concurrency: usize) -> Self {
        info!(
            "Initialized BatchProcessor with max_concurrency={}",
            max_concurrency
        );
        Self {
            orchestrator,
            concurrency_limiter: Arc::new(Semaphore::new(max_concurrency)),
            max_concurrency,
        }
    }

    /// Process multiple documents with bounded concurrency
    ///
    /// Each document is processed independently in its own task. Failed documents
    /// do not affect the processing of other documents. Tasks will wait for a
    /// semaphore permit before starting the pipeline.
    ///
    /// # Arguments
    /// * `documents` - Vector of documents to process
    ///
    /// # Returns
    /// * Number of documents successfully spawned for processing
    pub async fn process_batch(&self, documents: Vec<BatchDocument>) -> Result<usize, AppError> {
        let total_documents = documents.len();
        info!(
            "Starting batch processing of {} documents with concurrency limit {}",
            total_documents, self.max_concurrency
        );

        let mut spawned_count = 0;

        for (idx, doc) in documents.into_iter().enumerate() {
            let orchestrator = self.orchestrator.clone();
            let semaphore = self.concurrency_limiter.clone();
            let document_id = doc.document_id;
            let filename = doc.filename.clone();

            // Spawn independent task for each document
            tokio::spawn(async move {
                // Acquire semaphore permit (will wait if at max concurrency)
                let _permit = match semaphore.acquire().await {
                    Ok(permit) => {
                        debug!(
                            document_id = %document_id,
                            filename = %filename,
                            position = idx + 1,
                            total = total_documents,
                            "Acquired concurrency permit"
                        );
                        permit
                    }
                    Err(e) => {
                        error!(
                            document_id = %document_id,
                            filename = %filename,
                            error = %e,
                            "Failed to acquire semaphore permit"
                        );
                        return;
                    }
                };

                info!(
                    document_id = %document_id,
                    filename = %filename,
                    position = idx + 1,
                    total = total_documents,
                    "Starting pipeline for document"
                );

                // Route based on file type
                let is_deal_tape = {
                    let extension = filename.rsplit('.').next().unwrap_or("").to_lowercase();
                    matches!(extension.as_str(), "xlsx" | "xls" | "csv")
                };

                if is_deal_tape {
                    // Process as deal tape
                    let originator_id = doc.originator_id.unwrap_or_else(|| {
                        warn!("No originator_id provided for deal tape, using nil UUID");
                        Uuid::nil()
                    });
                    orchestrator
                        .process_deal_tape(
                            document_id,
                            doc.file_bytes,
                            filename.clone(),
                            originator_id,
                        )
                        .await;
                } else {
                    // Process document through OCR pipeline
                    // Note: start_ocr_pipeline_with_bytes handles errors internally
                    // Document type will be automatically inferred during extraction
                    orchestrator
                        .start_ocr_pipeline_with_bytes(
                            document_id,
                            doc.file_bytes,
                            filename.clone(),
                        )
                        .await;
                }

                info!(
                    document_id = %document_id,
                    filename = %filename,
                    position = idx + 1,
                    total = total_documents,
                    "Pipeline processing initiated for document"
                );

                // Permit is automatically released when _permit is dropped
                debug!(
                    document_id = %document_id,
                    filename = %filename,
                    "Released concurrency permit"
                );
            });

            spawned_count += 1;
        }

        info!(
            "Successfully spawned {} document processing tasks",
            spawned_count
        );

        Ok(spawned_count)
    }

    /// Get the configured maximum concurrency
    #[allow(dead_code)]
    pub fn max_concurrency(&self) -> usize {
        self.max_concurrency
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_batch_processor_creation() {
        // This is a placeholder test structure
        // Actual tests would require mocking the orchestrator
        let _max_concurrency = 5;
        // let processor = BatchProcessor::new(mock_orchestrator, max_concurrency);
        // assert_eq!(processor.max_concurrency(), max_concurrency);
    }
}
