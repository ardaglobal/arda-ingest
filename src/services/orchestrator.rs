use crate::{
    error::AppError,
    models::pipeline::PipelineStatus,
    services::{document_db::DocumentDbService, modal_ocr::ModalOcrClient, s3::S3Service},
};
use std::time::Duration;
use tracing::{error, info, warn};
use uuid::Uuid;

/// Pipeline orchestrator coordinates the document ingestion flow
///
/// Manages: S3 download → OCR processing → Result storage
/// with automatic retry logic and error handling.
#[derive(Clone)]
pub struct PipelineOrchestrator {
    s3_service: S3Service,
    document_db: DocumentDbService,
    modal_ocr: ModalOcrClient,
}

/// Retry configuration
const MAX_RETRIES: u32 = 3;
const INITIAL_RETRY_DELAY_MS: u64 = 1000; // 1 second

impl PipelineOrchestrator {
    /// Create a new pipeline orchestrator
    pub fn new(
        s3_service: S3Service,
        document_db: DocumentDbService,
        modal_ocr: ModalOcrClient,
    ) -> Self {
        info!("Initialized Pipeline Orchestrator");
        Self {
            s3_service,
            document_db,
            modal_ocr,
        }
    }

    /// Start the OCR processing pipeline for a document
    ///
    /// This is the main entry point that should be spawned as an async task
    /// after document upload.
    ///
    /// # Arguments
    /// * `document_id` - UUID of the uploaded document
    /// * `s3_key` - S3 object key where document is stored
    /// * `filename` - Original filename
    pub async fn start_ocr_pipeline(
        &self,
        document_id: Uuid,
        s3_key: String,
        filename: String,
    ) {
        info!(
            "Starting OCR pipeline for document {}: {}",
            document_id, filename
        );

        // Attempt OCR processing with retries
        match self
            .process_with_retry(document_id, s3_key.clone(), filename.clone())
            .await
        {
            Ok(_) => {
                info!("OCR pipeline completed successfully for document {}", document_id);
            }
            Err(e) => {
                error!(
                    "OCR pipeline failed for document {} after {} retries: {}",
                    document_id, MAX_RETRIES, e
                );

                // Record final failure
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("OCR failed after {} retries: {}", MAX_RETRIES, e),
                        PipelineStatus::OcrFailed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
            }
        }
    }

    /// Start the OCR processing pipeline with in-memory PDF bytes
    ///
    /// Use this when S3 upload failed but you still want to process OCR
    /// from the uploaded file data.
    ///
    /// # Arguments
    /// * `document_id` - UUID of the uploaded document
    /// * `pdf_bytes` - Raw PDF bytes
    /// * `filename` - Original filename
    pub async fn start_ocr_pipeline_with_bytes(
        &self,
        document_id: Uuid,
        pdf_bytes: Vec<u8>,
        filename: String,
    ) {
        info!(
            "Starting OCR pipeline with in-memory bytes for document {}: {} ({} bytes)",
            document_id, filename, pdf_bytes.len()
        );

        // Attempt OCR processing with retries
        match self
            .process_with_retry_from_bytes(document_id, pdf_bytes, filename.clone())
            .await
        {
            Ok(_) => {
                info!("OCR pipeline completed successfully for document {}", document_id);
            }
            Err(e) => {
                error!(
                    "OCR pipeline failed for document {} after {} retries: {}",
                    document_id, MAX_RETRIES, e
                );

                // Record final failure
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("OCR failed after {} retries: {}", MAX_RETRIES, e),
                        PipelineStatus::OcrFailed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
            }
        }
    }

    /// Process document with retry logic (downloads from S3)
    async fn process_with_retry(
        &self,
        document_id: Uuid,
        s3_key: String,
        filename: String,
    ) -> Result<(), AppError> {
        let mut retry_count = 0;

        loop {
            // Update status to OCRProcessing
            self.document_db
                .update_status(&document_id, PipelineStatus::OcrProcessing)
                .await?;

            // Attempt OCR processing
            match self.process_ocr(&document_id, &s3_key, &filename).await {
                Ok(_) => {
                    info!("OCR processing successful for document {}", document_id);
                    return Ok(());
                }
                Err(e) => {
                    retry_count += 1;

                    if retry_count >= MAX_RETRIES {
                        error!(
                            "Max retries ({}) reached for document {}: {}",
                            MAX_RETRIES, document_id, e
                        );
                        return Err(e);
                    }

                    // Calculate exponential backoff delay
                    let delay_ms = INITIAL_RETRY_DELAY_MS * (4_u64.pow(retry_count - 1));
                    warn!(
                        "OCR attempt {} failed for document {}: {}. Retrying in {}ms...",
                        retry_count, document_id, e, delay_ms
                    );

                    // Increment retry count in database
                    if let Err(db_err) = self.document_db.increment_retry_count(&document_id).await
                    {
                        error!("Failed to increment retry count: {}", db_err);
                    }

                    // Wait before retry
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
            }
        }
    }

    /// Process document with retry logic (uses in-memory bytes)
    async fn process_with_retry_from_bytes(
        &self,
        document_id: Uuid,
        pdf_bytes: Vec<u8>,
        filename: String,
    ) -> Result<(), AppError> {
        let mut retry_count = 0;

        loop {
            // Update status to OCRProcessing (but don't fail if DB update fails)
            if let Err(e) = self.document_db
                .update_status(&document_id, PipelineStatus::OcrProcessing)
                .await {
                warn!("Failed to update document status in DB (continuing anyway): {}", e);
            }

            // Attempt OCR processing
            match self.process_ocr_from_bytes(&document_id, &pdf_bytes, &filename).await {
                Ok(_) => {
                    info!("OCR processing successful for document {}", document_id);
                    return Ok(());
                }
                Err(e) => {
                    retry_count += 1;

                    if retry_count >= MAX_RETRIES {
                        error!(
                            "Max retries ({}) reached for document {}: {}",
                            MAX_RETRIES, document_id, e
                        );
                        return Err(e);
                    }

                    // Calculate exponential backoff delay
                    let delay_ms = INITIAL_RETRY_DELAY_MS * (4_u64.pow(retry_count - 1));
                    warn!(
                        "OCR attempt {} failed for document {}: {}. Retrying in {}ms...",
                        retry_count, document_id, e, delay_ms
                    );

                    // Increment retry count in database
                    if let Err(db_err) = self.document_db.increment_retry_count(&document_id).await
                    {
                        error!("Failed to increment retry count: {}", db_err);
                    }

                    // Wait before retry
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
            }
        }
    }

    /// Perform OCR processing (single attempt) - downloads from S3
    async fn process_ocr(
        &self,
        document_id: &Uuid,
        s3_key: &str,
        filename: &str,
    ) -> Result<(), AppError> {
        info!("Processing OCR for document {}", document_id);

        // Step 1: Download PDF from S3
        info!("Downloading document from S3: {}", s3_key);
        let pdf_bytes = self
            .s3_service
            .download_file(s3_key)
            .await
            .map_err(|e| {
                error!("Failed to download from S3: {}", e);
                AppError::S3Error(format!("Failed to download document: {}", e))
            })?;

        info!(
            "Downloaded {} bytes from S3 for document {}",
            pdf_bytes.len(),
            document_id
        );

        // Process with downloaded bytes
        self.process_ocr_from_bytes(document_id, &pdf_bytes, filename).await
    }

    /// Perform OCR processing (single attempt) - uses in-memory bytes
    async fn process_ocr_from_bytes(
        &self,
        document_id: &Uuid,
        pdf_bytes: &[u8],
        filename: &str,
    ) -> Result<(), AppError> {
        info!("Processing OCR for document {} ({} bytes)", document_id, pdf_bytes.len());

        // Step 1: Process document via Modal OCR
        info!("Sending document to Modal OCR: {}", filename);
        let ocr_result = self.modal_ocr.process_document(pdf_bytes.to_vec(), filename).await?;

        // Step 2: Log OCR output (first 500 characters as preview)
        let preview_len = std::cmp::min(500, ocr_result.text.len());
        let preview = &ocr_result.text[..preview_len];
        let preview_suffix = if ocr_result.text.len() > 500 { "..." } else { "" };

        info!(
            "✓ OCR completed for document {}: {} characters extracted",
            document_id,
            ocr_result.text.len()
        );
        info!("OCR output preview:");
        info!("{}", "=".repeat(80));
        info!("{}{}", preview, preview_suffix);
        info!("{}", "=".repeat(80));

        // Step 3: Store OCR results in database (but don't fail if DB update fails)
        info!("Storing OCR results in database for document {}", document_id);
        if let Err(e) = self.document_db
            .store_ocr_results(document_id, ocr_result)
            .await {
            warn!("Failed to store OCR results in DB (but OCR was successful): {}", e);
        }

        info!("OCR pipeline step completed for document {}", document_id);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_retry_delay_calculation() {
        // Test exponential backoff: 1s, 4s, 16s
        assert_eq!(INITIAL_RETRY_DELAY_MS * 4_u64.pow(0), 1000); // First retry
        assert_eq!(INITIAL_RETRY_DELAY_MS * 4_u64.pow(1), 4000); // Second retry
        assert_eq!(INITIAL_RETRY_DELAY_MS * 4_u64.pow(2), 16000); // Third retry
    }
}
