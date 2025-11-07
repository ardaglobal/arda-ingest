use crate::{
    error::AppError,
    models::{document_types::DocumentType, extraction::ExtractionTemplate, pipeline::PipelineStatus},
    services::{
        arda_api::ArdaApiClient, document_db::DocumentDbService, modal_embedding::ModalEmbeddingClient,
        modal_extract::ModalExtractClient, modal_ocr::ModalOcrClient, s3::S3Service,
        text_preprocessor::TextPreprocessor,
    },
};
use std::time::Duration;
use tracing::{error, info, warn};
use uuid::Uuid;

/// Pipeline orchestrator coordinates the document ingestion flow
///
/// Manages: S3 download → OCR processing → Text preprocessing → Parallel (NuExtract + Embeddings) → Result storage → PostgreSQL insertion
/// with automatic retry logic and error handling.
#[derive(Clone)]
pub struct PipelineOrchestrator {
    s3_service: S3Service,
    document_db: DocumentDbService,
    modal_ocr: ModalOcrClient,
    modal_extract: ModalExtractClient,
    modal_embedding: ModalEmbeddingClient,
    arda_api: ArdaApiClient,
    text_preprocessor: TextPreprocessor,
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
        modal_extract: ModalExtractClient,
        modal_embedding: ModalEmbeddingClient,
        arda_api: ArdaApiClient,
    ) -> Self {
        info!("Initialized Pipeline Orchestrator with embedding support");
        Self {
            s3_service,
            document_db,
            modal_ocr,
            modal_extract,
            modal_embedding,
            arda_api,
            text_preprocessor: TextPreprocessor::new(),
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
    /// * `document_type` - Optional document type for schema selection
    pub async fn start_ocr_pipeline_with_bytes(
        &self,
        document_id: Uuid,
        pdf_bytes: Vec<u8>,
        filename: String,
        document_type: Option<DocumentType>,
    ) {
        info!(
            "Starting OCR pipeline with in-memory bytes for document {}: {} ({} bytes, type: {:?})",
            document_id, filename, pdf_bytes.len(), document_type
        );

        // Attempt OCR processing with retries
        match self
            .process_with_retry_from_bytes(document_id, pdf_bytes, filename.clone(), document_type)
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
        document_type: Option<DocumentType>,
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
            match self.process_ocr_from_bytes(&document_id, &pdf_bytes, &filename, document_type).await {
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

        // Process with downloaded bytes (no document_type for S3-based pipeline)
        self.process_ocr_from_bytes(document_id, &pdf_bytes, filename, None).await
    }

    /// Perform OCR processing (single attempt) - uses in-memory bytes
    async fn process_ocr_from_bytes(
        &self,
        document_id: &Uuid,
        pdf_bytes: &[u8],
        filename: &str,
        document_type: Option<DocumentType>,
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
        let ocr_text = ocr_result.text.clone();
        if let Err(e) = self.document_db
            .store_ocr_results(document_id, ocr_result)
            .await {
            warn!("Failed to store OCR results in DB (but OCR was successful): {}", e);
        }

        info!("OCR pipeline step completed for document {}", document_id);

        // Step 4: Start extraction and embedding pipelines in parallel
        info!("Starting parallel extraction and embedding pipelines for document {}", document_id);

        // Clone necessary data for parallel tasks
        let extraction_text = ocr_text.clone();
        let embedding_text = ocr_text.clone();
        let extraction_doc_id = *document_id;
        let embedding_doc_id = *document_id;

        // Run extraction and embedding in parallel using tokio::join!
        let (extraction_result, embedding_result) = tokio::join!(
            self.process_extraction(&extraction_doc_id, &extraction_text, document_type),
            self.process_embeddings(&embedding_doc_id, &embedding_text)
        );

        // Handle extraction result
        if let Err(e) = extraction_result {
            error!("Extraction pipeline failed for document {}: {}", document_id, e);
            if let Err(db_err) = self.document_db
                .record_error(
                    document_id,
                    format!("Extraction failed: {}", e),
                    PipelineStatus::Failed,
                )
                .await {
                error!("Failed to record extraction error in database: {}", db_err);
            }
            return Err(e);
        }

        // Handle embedding result (embedding failures block the pipeline)
        if let Err(e) = embedding_result {
            error!("Embedding pipeline failed for document {}: {}", document_id, e);
            if let Err(db_err) = self.document_db
                .record_error(
                    document_id,
                    format!("Embedding failed: {}", e),
                    PipelineStatus::Failed,
                )
                .await {
                error!("Failed to record embedding error in database: {}", db_err);
            }
            return Err(e);
        }

        info!("✅ Parallel extraction and embedding completed successfully for document {}", document_id);

        Ok(())
    }

    /// Process extraction from OCR text
    async fn process_extraction(
        &self,
        document_id: &Uuid,
        ocr_text: &str,
        document_type: Option<DocumentType>,
    ) -> Result<(), AppError> {
        info!("Processing extraction for document {}", document_id);

        // Update status to Sectioning (but don't fail if DB update fails)
        if let Err(e) = self.document_db
            .update_status(document_id, PipelineStatus::Sectioning)
            .await {
            warn!("Failed to update document status to Sectioning (continuing anyway): {}", e);
        }

        // Step 1: Preprocess OCR text
        info!("Preprocessing OCR text for document {}", document_id);
        let cleaned_text = self.text_preprocessor.preprocess(ocr_text);

        // Step 2: Split into sections
        info!("Splitting text into sections for document {}", document_id);
        let sections = self.text_preprocessor.split_into_sections(&cleaned_text);
        info!("Split into {} sections for document {}", sections.len(), document_id);

        // Update status to Extracting (but don't fail if DB update fails)
        if let Err(e) = self.document_db
            .update_status(document_id, PipelineStatus::Extracting)
            .await {
            warn!("Failed to update document status to Extracting (continuing anyway): {}", e);
        }

        // Step 3: Extract structured information using NuExtract
        info!("Extracting structured data for document {}", document_id);

        // Select template based on document type
        let doc_type = document_type.unwrap_or(DocumentType::Generic);
        info!("Using extraction template for document type: {:?}", doc_type);

        let template = ExtractionTemplate::for_document_type(doc_type);

        let extraction_results = self.modal_extract
            .extract_batch_with_json_template(&sections, &template)
            .await?;

        info!(
            "Extraction completed for document {}: {} sections processed",
            document_id,
            extraction_results.len()
        );

        // Print extracted JSON for testing/debugging
        info!("📊 EXTRACTED JSON (Document Type: {:?}):", doc_type);
        info!("{}", "=".repeat(80));
        for (i, result) in extraction_results.iter().enumerate() {
            info!("Section {} extraction:", i + 1);
            if let Ok(pretty_json) = serde_json::to_string_pretty(&result.extraction) {
                info!("{}", pretty_json);
            } else {
                info!("{:?}", result.extraction);
            }
            info!("{}", "-".repeat(80));
        }
        info!("{}", "=".repeat(80));

        // Step 4: Store extraction results in SurrealDB (but don't fail if DB update fails)
        info!("Storing extraction results in SurrealDB for document {}", document_id);
        if let Err(e) = self.document_db
            .store_extraction_results(document_id, extraction_results.clone())
            .await {
            warn!("Failed to store extraction results in DB (but extraction was successful): {}", e);
        }

        // Step 5: Insert extracted data into PostgreSQL via ARDA Credit Server
        info!("💾 Inserting extracted data into PostgreSQL for document {}", document_id);
        if let Err(e) = self.insert_into_postgres(document_id, &extraction_results, doc_type).await {
            error!("Failed to insert into PostgreSQL: {}", e);
            // Update status to reflect PostgreSQL insertion failure
            if let Err(db_err) = self.document_db
                .record_error(
                    document_id,
                    format!("PostgreSQL insertion failed: {}", e),
                    PipelineStatus::Failed,
                )
                .await {
                error!("Failed to record PostgreSQL error in database: {}", db_err);
            }
            return Err(e);
        }

        // Update status to Complete after successful PostgreSQL insertion
        if let Err(e) = self.document_db
            .update_status(document_id, PipelineStatus::Complete)
            .await {
            warn!("Failed to update document status to Complete (continuing anyway): {}", e);
        }

        info!("✅ Extraction pipeline completed successfully for document {}", document_id);

        Ok(())
    }

    /// Process embeddings from OCR text
    ///
    /// Splits text into chunks, generates embeddings, and stores them in SurrealDB.
    async fn process_embeddings(
        &self,
        document_id: &Uuid,
        ocr_text: &str,
    ) -> Result<(), AppError> {
        info!("Processing embeddings for document {}", document_id);

        // Step 1: Preprocess OCR text
        info!("Preprocessing OCR text for embeddings");
        let cleaned_text = self.text_preprocessor.preprocess(ocr_text);

        // Step 2: Split into sections/chunks
        info!("Splitting text into chunks for embedding");
        let chunks = self.text_preprocessor.split_into_sections(&cleaned_text);
        info!("Split into {} chunks for embedding", chunks.len());

        if chunks.is_empty() {
            warn!("No text chunks to embed for document {}", document_id);
            return Ok(());
        }

        // Step 3: Generate embeddings for all chunks
        info!("Generating embeddings for {} chunks", chunks.len());
        let embedding_result = self
            .modal_embedding
            .embed_batch(&document_id.to_string(), chunks)
            .await?;

        info!(
            "✓ Embeddings generated: {}/{} chunks successful ({:.1}% success rate)",
            embedding_result.successful,
            embedding_result.total_chunks,
            embedding_result.success_rate()
        );

        // Step 4: Store embeddings in SurrealDB
        info!(
            "Storing {} embedding chunks in SurrealDB for document {}",
            embedding_result.chunks.len(),
            document_id
        );

        self.document_db
            .store_embeddings(embedding_result.chunks)
            .await?;

        info!(
            "✅ Embedding pipeline completed successfully for document {}",
            document_id
        );

        Ok(())
    }

    /// Insert extracted data into PostgreSQL via ARDA Credit Server API
    ///
    /// This method transforms the extracted data into the format expected by
    /// the ARDA Credit Server and inserts it into the appropriate PostgreSQL table
    /// based on the document type.
    async fn insert_into_postgres(
        &self,
        document_id: &Uuid,
        extraction_results: &[crate::models::extraction::ExtractionResult],
        document_type: DocumentType,
    ) -> Result<(), AppError> {
        info!(
            "Preparing to insert extracted data into PostgreSQL (document_type: {:?})",
            document_type
        );

        // Aggregate all extraction results into a single JSON object
        // In a multi-section document, we may want to merge or select the best extraction
        if extraction_results.is_empty() {
            warn!("No extraction results to insert into PostgreSQL");
            return Ok(());
        }

        // For now, use the first extraction result
        // TODO: Implement proper merging strategy for multi-section documents
        let extraction_data = &extraction_results[0].extraction;

        // Log what we're about to insert
        info!("Inserting data for document {} (type: {:?})", document_id, document_type);

        // TODO: Transform GeneralExtractionSchema to document-specific API request format
        // The challenge is that NuExtract returns GeneralExtractionSchema, but we need
        // document-specific schemas (CreditAgreementSchema, FeeLetterSchema, etc.)
        //
        // Approach 1: Update modal_extract to return document-specific schemas
        // Approach 2: Add transformation logic here to convert general -> specific
        // Approach 3: Update extraction templates to ensure NuExtract returns correct format

        info!("⚠️  PostgreSQL insertion not yet implemented");
        info!("   Next steps:");
        info!("   1. Transform extracted data from GeneralExtractionSchema to document-specific format");
        info!("   2. Map to ARDA API request types (CreateCreditAgreementApiRequest, etc.)");
        info!("   3. Call appropriate ARDA API endpoint based on document_type");
        info!("   4. Handle API response and errors");

        // Example of what the implementation should look like:
        // match document_type {
        //     DocumentType::CreditAgreement => {
        //         let request = CreateCreditAgreementApiRequest {
        //             document_id: document_id.to_string(),
        //             // ... map other fields from extraction_data
        //         };
        //         self.arda_api.create_credit_agreement(request).await?;
        //     }
        //     DocumentType::FeeLetter => {
        //         let request = CreateFeeLetterApiRequest { ... };
        //         self.arda_api.create_fee_letter(request).await?;
        //     }
        //     // ... other document types
        // }

        // For testing, log the extracted JSON that would be inserted
        if let Ok(json_str) = serde_json::to_string_pretty(&extraction_data) {
            info!("📤 Data that would be sent to PostgreSQL:");
            info!("{}", "=".repeat(80));
            info!("{}", json_str);
            info!("{}", "=".repeat(80));
        }

        // Temporarily return Ok to allow testing of the rest of the pipeline
        // Change this to return an error once you're ready to enforce PostgreSQL insertion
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
