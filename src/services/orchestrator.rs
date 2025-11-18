use crate::{
    error::AppError,
    models::{document_types::DocumentType, extraction::ExtractionTemplate, loan_tape::BulkCreateLoanTapeRequest, pipeline::PipelineStatus},
    services::{
        arda_api::ArdaApiClient, deal_tape_parser::DealTapeParser,
        deal_tape_validator::DealTapeValidator, document_db::DocumentDbService,
        loan_tape_transformer::LoanTapeTransformer, modal_embedding::ModalEmbeddingClient,
        modal_extract::ModalExtractClient, modal_ocr::ModalOcrClient, s3::S3Service,
        text_preprocessor::TextPreprocessor,
    },
};
use std::time::Duration;
use tracing::{debug, error, info, warn};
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

    /// Process a deal tape (.xlsx/.csv file)
    ///
    /// Parses the file, validates data, stores raw JSON, and sends to ARDA Credit Server
    ///
    /// # Arguments
    /// * `document_id` - UUID of the uploaded document
    /// * `file_bytes` - Raw file bytes
    /// * `filename` - Original filename
    pub async fn process_deal_tape(
        &self,
        document_id: Uuid,
        file_bytes: Vec<u8>,
        filename: String,
        originator_id: Uuid,
    ) {
        info!(
            "Starting deal tape processing for document {}: {} ({} bytes)",
            document_id,
            filename,
            file_bytes.len()
        );

        // Step 1: Parse the deal tape
        let parsed = match DealTapeParser::parse(&file_bytes, &filename) {
            Ok(parsed) => {
                info!(
                    "Successfully parsed deal tape: {} sheets, {} total rows",
                    parsed.sheets.len(),
                    parsed.total_rows
                );
                parsed
            }
            Err(e) => {
                error!("Failed to parse deal tape: {}", e);
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("Deal tape parsing failed: {}", e),
                        PipelineStatus::Failed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
                return;
            }
        };

        // Step 2: Validate the deal tape
        let validation = match DealTapeValidator::validate(&parsed) {
            Ok(validation) => validation,
            Err(e) => {
                error!("Failed to validate deal tape: {}", e);
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("Deal tape validation failed: {}", e),
                        PipelineStatus::Failed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
                return;
            }
        };

        if !validation.valid {
            error!(
                "Deal tape validation failed with {} errors: {:?}",
                validation.errors.len(),
                validation.errors
            );
            if let Err(db_err) = self
                .document_db
                .record_error(
                    &document_id,
                    format!("Deal tape validation failed: {} errors", validation.errors.len()),
                    PipelineStatus::Failed,
                )
                .await
            {
                error!("Failed to record error in database: {}", db_err);
            }
            return;
        }

        if !validation.warnings.is_empty() {
            warn!(
                "Deal tape has {} warnings: {:?}",
                validation.warnings.len(),
                validation.warnings
            );
        }

        // Step 3: Convert to JSON for storage
        let deal_tape_json = match serde_json::to_value(&parsed) {
            Ok(json) => json,
            Err(e) => {
                error!("Failed to serialize deal tape to JSON: {}", e);
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("Failed to serialize deal tape: {}", e),
                        PipelineStatus::Failed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
                return;
            }
        };

        // Step 4: Store raw JSON in SurrealDB
        if let Err(e) = self
            .document_db
            .store_deal_tape_data(&document_id, deal_tape_json.clone())
            .await
        {
            error!("Failed to store deal tape data: {}", e);
            if let Err(db_err) = self
                .document_db
                .record_error(
                    &document_id,
                    format!("Failed to store deal tape data: {}", e),
                    PipelineStatus::Failed,
                )
                .await
            {
                error!("Failed to record error in database: {}", db_err);
            }
            return;
        }

        // Step 5: Transform parsed data to loan tape requests
        let loan_tape_requests = match LoanTapeTransformer::transform(&parsed, originator_id) {
            Ok(requests) => {
                info!(
                    "Successfully transformed {} loan tape records",
                    requests.len()
                );
                requests
            }
            Err(e) => {
                error!("Failed to transform deal tape data: {}", e);
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("Deal tape transformation failed: {}", e),
                        PipelineStatus::Failed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
                return;
            }
        };

        // Step 6: Send to ARDA Credit Server loan tape endpoint
        let bulk_request = BulkCreateLoanTapeRequest {
            records: loan_tape_requests,
        };

        match self.arda_api.create_bulk_loan_tape(bulk_request).await {
            Ok(response) => {
                info!(
                    "✅ Successfully created {} loan tape records in ARDA Credit Server (document {})",
                    response.created_count,
                    document_id
                );

                // Update document status to completed
                if let Err(db_err) = self
                    .document_db
                    .update_status(&document_id, PipelineStatus::Complete)
                    .await
                {
                    error!("Failed to update document status: {}", db_err);
                }
            }
            Err(e) => {
                error!("Failed to create loan tape records: {}", e);
                if let Err(db_err) = self
                    .document_db
                    .record_error(
                        &document_id,
                        format!("Failed to create loan tape records: {}", e),
                        PipelineStatus::Failed,
                    )
                    .await
                {
                    error!("Failed to record error in database: {}", db_err);
                }
                return;
            }
        }

        info!(
            "✅ Deal tape processing completed successfully for document {}",
            document_id
        );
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
            self.process_extraction(&extraction_doc_id, &extraction_text),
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

        // Use Generic template for initial extraction - document type will be inferred from results
        info!("Using Generic extraction template (document type will be inferred from results)");

        let template = ExtractionTemplate::for_document_type(DocumentType::Generic);

        // Use sequential extraction to avoid Modal cold starts
        info!("Using sequential extraction to keep Modal container warm");

        // Convert template to JSON Value for the API
        let template_json = serde_json::to_value(&template).map_err(|e| {
            error!("Failed to serialize extraction template: {}", e);
            AppError::InternalError(format!("Template serialization failed: {}", e))
        })?;

        let extraction_results = self.modal_extract
            .extract_batch_with_json_template(&sections, &template_json)
            .await?;

        info!(
            "Extraction completed for document {}: {} sections processed",
            document_id,
            extraction_results.len()
        );

        // Step 4: Infer document type from extraction results
        let inferred_doc_type = Self::infer_document_type(&extraction_results);
        info!("Inferred document type from extraction: {:?}", inferred_doc_type);

        // Print extracted JSON for testing/debugging
        info!("📊 EXTRACTED JSON (Inferred Document Type: {:?}):", inferred_doc_type);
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

        // Step 5: Store extraction results in SurrealDB (but don't fail if DB update fails)
        info!("Storing extraction results in SurrealDB for document {}", document_id);
        if let Err(e) = self.document_db
            .store_extraction_results(document_id, extraction_results.clone())
            .await {
            warn!("Failed to store extraction results in DB (but extraction was successful): {}", e);
        }

        // Step 6: Set status to PendingUserReview - user must confirm before ARDA insertion
        info!("⏸️  Extraction complete - awaiting user review and confirmation");
        if let Err(e) = self.document_db
            .update_status(document_id, PipelineStatus::PendingUserReview)
            .await {
            warn!("Failed to update document status to PendingUserReview (continuing anyway): {}", e);
        }

        info!("✅ Extraction pipeline completed - awaiting user confirmation for document {}", document_id);

        Ok(())
    }

    /// Confirm extraction and insert into PostgreSQL via ARDA Credit Server
    ///
    /// Skip insertion and mark document as complete (for testing)
    ///
    /// This method skips the PostgreSQL insertion step and directly marks
    /// the document as complete. Useful for testing the UI without actually
    /// inserting data.
    pub async fn skip_insertion(
        &self,
        document_id: &Uuid,
    ) -> Result<(), AppError> {
        info!("Skipping insertion for document {} (testing mode)", document_id);

        // Get document record to verify it exists
        let record = self.document_db.get_document(document_id).await?.ok_or_else(|| {
            error!("Document not found: {}", document_id);
            AppError::InvalidFile(format!("Document not found: {}", document_id))
        })?;

        // Check if document is in PendingUserReview status
        if record.status != "pending_user_review" {
            error!("Document {} is not in pending_user_review status (current: {})", document_id, record.status);
            return Err(AppError::ValidationError(format!(
                "Document must be in pending_user_review status to skip. Current status: {}",
                record.status
            )));
        }

        // Update status to Complete without inserting data
        if let Err(e) = self.document_db
            .update_status(document_id, PipelineStatus::Complete)
            .await {
            error!("Failed to update document status to Complete: {}", e);
            return Err(e);
        }

        info!("✅ Document {} marked as complete (insertion skipped)", document_id);

        Ok(())
    }

    /// Called after user reviews and confirms the extraction results.
    /// This method retrieves the stored extraction results and inserts them into PostgreSQL.
    pub async fn confirm_and_insert_extraction(
        &self,
        document_id: &Uuid,
    ) -> Result<(), AppError> {
        info!("User confirmed extraction for document {} - proceeding with PostgreSQL insertion", document_id);

        // Get document record to retrieve extraction results and document type
        let record = self.document_db.get_document(document_id).await?.ok_or_else(|| {
            error!("Document not found: {}", document_id);
            AppError::InvalidFile(format!("Document not found: {}", document_id))
        })?;

        // Check if document is in PendingUserReview status
        if record.status != "pending_user_review" {
            error!("Document {} is not in pending_user_review status (current: {})", document_id, record.status);
            return Err(AppError::ValidationError(format!(
                "Document must be in pending_user_review status to confirm extraction. Current status: {}",
                record.status
            )));
        }

        // Get extraction results
        let extraction_results = record.extraction_results.ok_or_else(|| {
            error!("No extraction results found for document {}", document_id);
            AppError::ValidationError("No extraction results available for this document".to_string())
        })?;

        // Infer document type from extraction results
        let inferred_doc_type = Self::infer_document_type(&extraction_results);
        info!("Inferred document type: {:?}", inferred_doc_type);

        // Update status to Inserting
        if let Err(e) = self.document_db
            .update_status(document_id, PipelineStatus::Inserting)
            .await {
            warn!("Failed to update status to Inserting: {}", e);
        }

        // Insert into PostgreSQL via ARDA Credit Server
        info!("💾 Inserting confirmed data into PostgreSQL for document {}", document_id);
        if let Err(e) = self.insert_into_postgres(document_id, &extraction_results, inferred_doc_type).await {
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

        info!("✅ Extraction confirmed and inserted successfully for document {}", document_id);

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

    /// Infer document type from extraction results
    ///
    /// Analyzes the document_type field from all extraction results and returns
    /// the most commonly identified type. Prioritizes specific document types
    /// (like "Fee Letter") over generic ones (like "Letter Agreement").
    fn infer_document_type(
        extraction_results: &[crate::models::extraction::ExtractionResult],
    ) -> DocumentType {
        use std::collections::HashMap;

        let mut type_counts: HashMap<String, usize> = HashMap::new();

        // Count document type occurrences across all sections
        for result in extraction_results {
            if let Some(ref doc_type_str) = result.extraction.document_info.document_type {
                if !doc_type_str.is_empty() {
                    *type_counts.entry(doc_type_str.clone()).or_insert(0) += 1;
                }
            }
        }

        // Define priority order for document types (higher = more specific)
        let get_priority = |doc_type_str: &str| -> u8 {
            match DocumentType::from_str(doc_type_str) {
                Some(DocumentType::CreditAgreement) => 10,
                Some(DocumentType::FeeLetter) => 10,
                Some(DocumentType::SecurityAgreement) => 10,
                Some(DocumentType::Guaranty) => 10,
                Some(DocumentType::Assignment) => 10,
                Some(DocumentType::Participation) => 10,
                Some(DocumentType::LegalOpinion) => 10,
                Some(DocumentType::Generic) => 1,  // Low priority for generic
                None => 0,  // Unmapped types get lowest priority
            }
        };

        // Find the document type with highest count, breaking ties by priority
        let most_common = type_counts
            .into_iter()
            .max_by(|(type_a, count_a), (type_b, count_b)| {
                // First compare by count
                match count_a.cmp(count_b) {
                    std::cmp::Ordering::Equal => {
                        // If counts are equal, compare by priority
                        get_priority(type_a).cmp(&get_priority(type_b))
                    }
                    other => other,
                }
            })
            .map(|(doc_type, _)| doc_type);

        // Try to map to DocumentType enum
        if let Some(doc_type_str) = most_common {
            info!("Most common extracted document_type: '{}'", doc_type_str);

            if let Some(doc_type) = DocumentType::from_str(&doc_type_str) {
                info!("Mapped '{}' to {:?}", doc_type_str, doc_type);
                return doc_type;
            } else {
                warn!(
                    "Could not map extracted document_type '{}' to known DocumentType enum. Defaulting to Generic.",
                    doc_type_str
                );
            }
        } else {
            info!("No document_type found in extraction results. Defaulting to Generic.");
        }

        DocumentType::Generic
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

        // Skip insertion for generic documents
        if document_type == DocumentType::Generic {
            info!("Skipping PostgreSQL insertion for generic document type");
            return Ok(());
        }

        // Transform extraction data to document-specific API request
        use crate::services::extraction_transformer::ExtractionTransformer;
        use crate::models::taxonomy::TaxonomyDocument;

        let taxonomy_doc = ExtractionTransformer::transform(
            document_id,
            document_type,
            extraction_data,
            None, // TODO: Add document hash from S3 or calculate from file
        )?;

        // Call the appropriate ARDA API endpoint based on document type
        let response = match taxonomy_doc {
            TaxonomyDocument::CreditAgreement(request) => {
                info!("Creating credit agreement in ARDA Credit Server");
                self.arda_api.create_credit_agreement(request).await?
            }
            TaxonomyDocument::FeeLetter(request) => {
                info!("Creating fee letter in ARDA Credit Server");
                self.arda_api.create_fee_letter(request).await?
            }
            TaxonomyDocument::SecurityAgreement(request) => {
                info!("Creating security agreement in ARDA Credit Server");
                self.arda_api.create_security_agreement(request).await?
            }
            TaxonomyDocument::Guaranty(request) => {
                info!("Creating guaranty in ARDA Credit Server");
                self.arda_api.create_guaranty(request).await?
            }
            TaxonomyDocument::AssignmentAssumptionAgreement(request) => {
                info!("Creating assignment & assumption agreement in ARDA Credit Server");
                self.arda_api.create_assignment_assumption_agreement(request).await?
            }
            TaxonomyDocument::ParticipationAgreement(request) => {
                info!("Creating participation agreement in ARDA Credit Server");
                self.arda_api.create_participation_agreement(request).await?
            }
            TaxonomyDocument::LegalOpinion(request) => {
                info!("Creating legal opinion in ARDA Credit Server");
                self.arda_api.create_legal_opinion(request).await?
            }
            TaxonomyDocument::AccountControlAgreement(request) => {
                info!("Creating account control agreement in ARDA Credit Server");
                self.arda_api.create_account_control_agreement(request).await?
            }
            TaxonomyDocument::UccFinancingStatement(request) => {
                info!("Creating UCC financing statement in ARDA Credit Server");
                self.arda_api.create_ucc_financing_statement(request).await?
            }
            TaxonomyDocument::SsiRecord(request) => {
                info!("Creating SSI record in ARDA Credit Server");
                self.arda_api.create_ssi_record(request).await?
            }
            TaxonomyDocument::SecondaryTrade(request) => {
                info!("Creating secondary trade in ARDA Credit Server");
                self.arda_api.create_secondary_trade(request).await?
            }
        };

        info!("✅ Successfully inserted document into PostgreSQL via ARDA API");
        info!("   Taxonomy ID: {}", response.id);

        // Log the response data for debugging
        if let Ok(json_str) = serde_json::to_string_pretty(&response.data) {
            debug!("📥 Response from ARDA API:");
            debug!("{}", json_str);
        }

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
