use crate::{
    config::NuExtractConfig,
    error::AppError,
    models::{
        document::DocumentType,
        extraction::ExtractionResult,
        loan_tape::{BulkCreateLoanTapeRequest, LoanTapeEntry, LoanTapeEntryData},
        pipeline::PipelineStatus,
    },
    services::{
        arda_api::ArdaApiClient,
        document_classifier::DocumentClassifier,
        document_db::DocumentDbService,
        embedding::EmbeddingClient,
        extract::ExtractClient,
        loan_tape_processing::{
            DealTapeParser, DealTapeValidator, FormatDetector, LoanTapeTransformer,
        },
        ocr::OcrClient,
        text_preprocessor::TextPreprocessor,
    },
    utils::truncate_safe,
};
use futures::future::join_all;
use serde_json::Value;
use std::{str::FromStr, time::Duration};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Pipeline orchestrator coordinates the document ingestion flow
///
/// Manages: S3 download → OCR processing → Text preprocessing → Parallel (NuExtract + Embeddings) → Result storage → PostgreSQL insertion
/// with automatic retry logic and error handling.
#[derive(Clone)]
pub struct PipelineOrchestrator {
    document_db: DocumentDbService,
    ocr_client: OcrClient,
    extract_client: ExtractClient,
    embedding_client: EmbeddingClient,
    arda_api: ArdaApiClient,
    text_preprocessor: TextPreprocessor,
    document_classifier: DocumentClassifier,
    nuextract_config: NuExtractConfig,
}

/// Retry configuration
const MAX_RETRIES: u32 = 3;
const INITIAL_RETRY_DELAY_MS: u64 = 1000; // 1 second

impl PipelineOrchestrator {
    /// Create a new pipeline orchestrator
    pub fn new(
        document_db: DocumentDbService,
        ocr_client: OcrClient,
        extract_client: ExtractClient,
        embedding_client: EmbeddingClient,
        arda_api: ArdaApiClient,
        nuextract_config: NuExtractConfig,
    ) -> Self {
        info!("Initialized Pipeline Orchestrator with embedding, deal extraction, and document classification support");
        Self {
            document_db,
            ocr_client,
            extract_client,
            embedding_client,
            arda_api,
            text_preprocessor: TextPreprocessor::new(),
            document_classifier: DocumentClassifier::new(),
            nuextract_config,
        }
    }

    /// Update progress for a document (helper method)
    async fn update_progress_step(&self, document_id: &Uuid, step: String, description: String) {
        // Get current progress or create new
        let mut progress = match self.document_db.get_document(document_id).await {
            Ok(Some(doc)) => doc
                .progress
                .and_then(|p| {
                    serde_json::from_value::<crate::models::progress::ProcessingProgress>(p).ok()
                })
                .unwrap_or_else(crate::models::progress::ProcessingProgress::new),
            _ => crate::models::progress::ProcessingProgress::new(),
        };

        progress.start_step(step, description);

        // Save updated progress
        if let Err(e) = self
            .document_db
            .update_progress(document_id, &progress)
            .await
        {
            warn!("Failed to update progress for {}: {}", document_id, e);
        }
    }

    /// Complete the current progress step
    async fn complete_progress_step(
        &self,
        document_id: &Uuid,
        success: bool,
        error: Option<String>,
    ) {
        if let Ok(Some(doc)) = self.document_db.get_document(document_id).await {
            if let Some(progress_json) = doc.progress {
                if let Ok(mut progress) = serde_json::from_value::<
                    crate::models::progress::ProcessingProgress,
                >(progress_json)
                {
                    progress.complete_step(success, error);
                    progress.estimate_remaining_time();

                    if let Err(e) = self
                        .document_db
                        .update_progress(document_id, &progress)
                        .await
                    {
                        warn!(
                            "Failed to complete progress step for {}: {}",
                            document_id, e
                        );
                    }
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
            document_id,
            filename,
            pdf_bytes.len()
        );

        // Attempt OCR processing with retries
        match self
            .process_with_retry_from_bytes(document_id, pdf_bytes, filename.clone())
            .await
        {
            Ok(_) => {
                info!(
                    "OCR pipeline completed successfully for document {}",
                    document_id
                );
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
        user_id: String,
    ) {
        info!(
            "Starting deal tape processing for document {}: {} ({} bytes) for user {}",
            document_id,
            filename,
            file_bytes.len(),
            user_id
        );

        // Initialize progress tracking for CSV processing
        self.update_progress_step(
            &document_id,
            "Processing CSV".to_string(),
            "Parsing and validating deal tape data".to_string(),
        )
        .await;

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

        // Step 1.5: Detect loan tape format
        if !parsed.sheets.is_empty() {
            let first_sheet = &parsed.sheets[0];
            let detected_format = FormatDetector::detect_format(&first_sheet.headers);
            info!(
                "📊 Detected loan tape format: {:?} - {}",
                detected_format,
                detected_format.description()
            );

            // Log header information for debugging
            debug!(
                "CSV headers ({}): {:?}",
                first_sheet.headers.len(),
                first_sheet.headers
            );
        }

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
                    format!(
                        "Deal tape validation failed: {} errors",
                        validation.errors.len()
                    ),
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

        // Step 4.5: Create individual loan tape entries for correlation
        info!("Creating loan tape entries for document {}", document_id);
        let mut loan_tape_entries = Vec::new();

        for sheet in &parsed.sheets {
            for (row_idx, row) in sheet.rows.iter().enumerate() {
                // Create entry data from the CSV row
                let entry_data = LoanTapeEntryData {
                    deal_id: row
                        .get("Deal ID")
                        .or_else(|| row.get("Loan ID"))
                        .or_else(|| row.get("deal_id"))
                        .or_else(|| row.get("loan_id"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    borrower_name: row
                        .get("Borrower")
                        .or_else(|| row.get("Borrower Name"))
                        .or_else(|| row.get("borrower"))
                        .or_else(|| row.get("borrower_name"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    lender_name: row
                        .get("Originator")
                        .or_else(|| row.get("Originator Name"))
                        .or_else(|| row.get("Lender"))
                        .or_else(|| row.get("Lender Name"))
                        .or_else(|| row.get("originator_name"))
                        .or_else(|| row.get("lender_name"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    investor_name: row
                        .get("Investor")
                        .or_else(|| row.get("Investor Name"))
                        .or_else(|| row.get("investor_name"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    principal_amount: row
                        .get("Principal Amount")
                        .or_else(|| row.get("Loan Amount"))
                        .or_else(|| row.get("Amount"))
                        .or_else(|| row.get("principal_amount"))
                        .or_else(|| row.get("loan_amount"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    outstanding_balance: row
                        .get("Outstanding Balance")
                        .or_else(|| row.get("Current Balance"))
                        .or_else(|| row.get("outstanding_balance"))
                        .or_else(|| row.get("current_balance"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    interest_rate: row
                        .get("Interest Rate")
                        .or_else(|| row.get("Rate"))
                        .or_else(|| row.get("interest_rate"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    origination_date: row
                        .get("Origination Date")
                        .or_else(|| row.get("Date Originated"))
                        .or_else(|| row.get("originated_at"))
                        .or_else(|| row.get("origination_date"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    maturity_date: row
                        .get("Maturity Date")
                        .or_else(|| row.get("Due Date"))
                        .or_else(|| row.get("maturity_date"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    deal_status: row
                        .get("Deal Status")
                        .or_else(|| row.get("Status"))
                        .or_else(|| row.get("deal_status"))
                        .or_else(|| row.get("loan_status"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty()),

                    raw_data: serde_json::to_value(row)
                        .unwrap_or(serde_json::Value::Object(serde_json::Map::new())),
                };

                // Create the entry (row_number is 1-indexed)
                let entry = LoanTapeEntry::new(document_id, row_idx + 1, &user_id, entry_data);

                // Store in database
                if let Err(e) = self.document_db.create_loan_tape_entry(&entry).await {
                    error!("Failed to create loan tape entry {}: {}", entry.id, e);
                    // Continue processing other entries even if one fails
                } else {
                    debug!("Created loan tape entry: {}", entry.id);
                    loan_tape_entries.push(entry);
                }
            }
        }

        info!(
            "Successfully created {} loan tape entries for document {}",
            loan_tape_entries.len(),
            document_id
        );

        // Step 5: Transform parsed data to loan tape requests (company names extracted from CSV)
        let loan_tape_requests = match LoanTapeTransformer::transform(&parsed) {
            Ok(requests) => {
                info!(
                    "Successfully transformed {} loan tape records for document ID {}",
                    requests.len(),
                    document_id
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
        // The server will auto-detect the consistent party and validate user membership
        // document_id is at the bulk request level (not per-record) since all records come from the same document
        let bulk_request = BulkCreateLoanTapeRequest {
            document_id,
            user_id,
            records: loan_tape_requests,
        };

        match self.arda_api.create_bulk_loan_tape(bulk_request).await {
            Ok(response) => {
                info!(
                    "✅ Successfully created {} loan tape records in ARDA Credit Server (document {})",
                    response.created_count,
                    document_id
                );

                // Update loan tape entries with record IDs from ARDA response
                if response.records.len() == loan_tape_entries.len() {
                    info!(
                        "Updating {} loan tape entries with record IDs",
                        loan_tape_entries.len()
                    );
                    for (mut entry, record) in
                        loan_tape_entries.into_iter().zip(response.records.iter())
                    {
                        entry.set_loan_tape_record_id(record.loan_id);
                        if let Err(e) = self.document_db.update_loan_tape_entry(&entry).await {
                            error!(
                                "Failed to update loan tape entry {} with record ID: {}",
                                entry.id, e
                            );
                        } else {
                            debug!(
                                "Updated entry {} with loan_tape_record_id {}",
                                entry.id, record.loan_id
                            );
                        }
                    }
                } else {
                    warn!(
                        "Mismatch in loan tape entry count: created {} entries but got {} records from API",
                        loan_tape_entries.len(),
                        response.records.len()
                    );
                }

                // Update document status to completed
                if let Err(db_err) = self
                    .document_db
                    .update_status(&document_id, PipelineStatus::Complete)
                    .await
                {
                    error!("Failed to update document status: {}", db_err);
                }

                // Mark progress as 100% complete (create if doesn't exist)
                if let Ok(Some(doc)) = self.document_db.get_document(&document_id).await {
                    let mut progress = doc
                        .progress
                        .and_then(|p| {
                            serde_json::from_value::<crate::models::progress::ProcessingProgress>(p)
                                .ok()
                        })
                        .unwrap_or_else(crate::models::progress::ProcessingProgress::new);

                    progress.mark_complete();
                    let _ = self
                        .document_db
                        .update_progress(&document_id, &progress)
                        .await;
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
            if let Err(e) = self
                .document_db
                .update_status(&document_id, PipelineStatus::OcrProcessing)
                .await
            {
                warn!(
                    "Failed to update document status in DB (continuing anyway): {}",
                    e
                );
            }

            // Attempt OCR processing
            match self
                .process_ocr_from_bytes(&document_id, &pdf_bytes, &filename)
                .await
            {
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

    /// Perform OCR processing (single attempt) - uses in-memory bytes
    async fn process_ocr_from_bytes(
        &self,
        document_id: &Uuid,
        pdf_bytes: &[u8],
        filename: &str,
    ) -> Result<(), AppError> {
        info!(
            "Processing OCR for document {} ({} bytes)",
            document_id,
            pdf_bytes.len()
        );

        // Update progress: OCR starting
        self.update_progress_step(
            document_id,
            "OCR Processing".to_string(),
            "Extracting text from document using AI-powered OCR".to_string(),
        )
        .await;

        // Step 1: Process document via Modal OCR
        info!("Sending document to Modal OCR: {}", filename);
        let ocr_result = self
            .ocr_client
            .process_document(pdf_bytes.to_vec(), filename)
            .await?;

        // Mark OCR step complete
        self.complete_progress_step(document_id, true, None).await;

        // Step 2: Log OCR output (first 500 characters as preview)
        let preview = truncate_safe(&ocr_result.text, 500);
        let preview_suffix = if ocr_result.text.len() > 500 {
            "..."
        } else {
            ""
        };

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
        info!(
            "Storing OCR results in database for document {}",
            document_id
        );
        let ocr_text = ocr_result.text.clone();
        if let Err(e) = self
            .document_db
            .store_ocr_results(document_id, ocr_result)
            .await
        {
            warn!(
                "Failed to store OCR results in DB (but OCR was successful): {}",
                e
            );
        }

        info!("OCR pipeline step completed for document {}", document_id);

        // Update progress: Starting extraction
        self.update_progress_step(
            document_id,
            "Text Extraction".to_string(),
            "Analyzing document structure and extracting structured data".to_string(),
        )
        .await;

        // Step 4: Start extraction, deal extraction, and embedding pipelines in parallel
        info!("Starting parallel extraction, deal extraction, and embedding pipelines for document {}", document_id);

        // Clone necessary data for parallel tasks
        let extraction_text = ocr_text.clone();
        let deal_text = ocr_text.clone();
        let embedding_text = ocr_text.clone();
        let extraction_doc_id = *document_id;
        let deal_doc_id = *document_id;
        let embedding_doc_id = *document_id;

        // Run extraction, deal extraction, and embedding in parallel using tokio::join!
        let (extraction_result, deal_extraction_result, embedding_result) = tokio::join!(
            self.process_extraction(&extraction_doc_id, &extraction_text),
            self.extract_deal_from_pdf(&deal_doc_id, &deal_text),
            self.process_embeddings(&embedding_doc_id, &embedding_text)
        );

        // Mark extraction step complete
        self.complete_progress_step(
            document_id,
            extraction_result.is_ok(),
            extraction_result.as_ref().err().map(|e| e.to_string()),
        )
        .await;

        // Handle deal extraction result - always store what we got
        match &deal_extraction_result {
            Ok(_) => {
                info!("✅ Deal extraction completed successfully");
            }
            Err(e) => {
                error!("❌ Deal extraction failed: {}", e);
                // Store error status so frontend can show manual entry form
                if let Err(db_err) = self
                    .document_db
                    .store_deal_extraction(
                        document_id,
                        serde_json::json!({
                            "document_id": document_id,
                            "deal": null,
                            "extracted_at": chrono::Utc::now(),
                            "confirmed": false,
                            "loan_tape_id": null,
                            "extraction_error": e.to_string()
                        }),
                    )
                    .await
                {
                    error!("Failed to store deal extraction error: {}", db_err);
                }
            }
        }

        // Handle extraction result
        if let Err(e) = extraction_result {
            error!(
                "Extraction pipeline failed for document {}: {}",
                document_id, e
            );
            if let Err(db_err) = self
                .document_db
                .record_error(
                    document_id,
                    format!("Extraction failed: {}", e),
                    PipelineStatus::Failed,
                )
                .await
            {
                error!("Failed to record extraction error in database: {}", db_err);
            }
            return Err(e);
        }

        // Handle embedding result (embedding failures block the pipeline)
        if let Err(e) = embedding_result {
            error!(
                "Embedding pipeline failed for document {}: {}",
                document_id, e
            );
            if let Err(db_err) = self
                .document_db
                .record_error(
                    document_id,
                    format!("Embedding failed: {}", e),
                    PipelineStatus::Failed,
                )
                .await
            {
                error!("Failed to record embedding error in database: {}", db_err);
            }
            return Err(e);
        }

        info!(
            "✅ Parallel extraction and embedding completed successfully for document {}",
            document_id
        );

        Ok(())
    }

    /// Process extraction from OCR text
    async fn process_extraction(&self, document_id: &Uuid, ocr_text: &str) -> Result<(), AppError> {
        info!("Processing extraction for document {}", document_id);

        // Get document to extract filename for classification
        let document = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Document {} not found", document_id)))?;
        let filename = document.filename.clone();

        // Update status to Sectioning (but don't fail if DB update fails)
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::Sectioning)
            .await
        {
            warn!(
                "Failed to update document status to Sectioning (continuing anyway): {}",
                e
            );
        }

        // Step 1: Preprocess OCR text
        info!("Preprocessing OCR text for document {}", document_id);
        let cleaned_text = self.text_preprocessor.preprocess(ocr_text);

        // Step 2: Classify document type early (before extraction)
        let ocr_preview = truncate_safe(&cleaned_text, 2000);
        let classification = self.document_classifier.classify(&filename, ocr_preview);

        info!(
            "Early document classification: {:?} (confidence: {:?}, signals: {:?})",
            classification.document_type, classification.confidence, classification.signals
        );

        // Step 3: Split into sections
        info!("Splitting text into sections for document {}", document_id);
        let sections = self.text_preprocessor.split_into_sections(&cleaned_text);
        info!(
            "Split into {} sections for document {}",
            sections.len(),
            document_id
        );

        // Update status to Extracting (but don't fail if DB update fails)
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::Extracting)
            .await
        {
            warn!(
                "Failed to update document status to Extracting (continuing anyway): {}",
                e
            );
        }

        // Step 4: Parallel extraction based on document type
        let extraction_results = match classification.document_type {
            DocumentType::CreditAgreement => {
                // Credit agreements need 3 extractions: main, collateral, and covenants
                let projects = self
                    .nuextract_config
                    .project_ids
                    .get_credit_agreement_projects();

                info!(
                    "Credit Agreement detected - extracting with {} projects in parallel: {:?}",
                    projects.len(),
                    projects
                );

                // Extract from all projects in parallel
                let start = std::time::Instant::now();
                let project_results = self.extract_multi_project(&sections, &projects).await?;

                info!(
                    "Multi-project extraction completed in {:?}",
                    start.elapsed()
                );

                // Merge results from both projects
                Self::merge_multi_project_results(project_results)
            }
            _ => {
                // Other document types use single project
                let project_id = self
                    .nuextract_config
                    .project_ids
                    .get_project_id(classification.document_type);

                info!(
                    "Extracting with NuExtract project: {} (type: {:?})",
                    project_id, classification.document_type
                );

                // Extract using single project
                let start = std::time::Instant::now();
                let results = self
                    .extract_client
                    .extract_batch(&sections, project_id)
                    .await?;

                info!("Extraction completed in {:?}", start.elapsed());
                results
            }
        };

        info!(
            "Extraction completed for document {}: {} sections processed",
            document_id,
            extraction_results.len()
        );

        // Step 4.5: Merge all section results into one comprehensive result
        let merged_extraction = Self::merge_section_results(extraction_results.clone());
        info!(
            "Merged {} sections into single comprehensive extraction",
            extraction_results.len()
        );

        // Log the merged result for debugging
        if let Ok(merged_json) = serde_json::to_string_pretty(&merged_extraction.extraction) {
            info!("📊 MERGED EXTRACTION RESULT:");
            info!("{}", "=".repeat(80));
            info!("{}", merged_json);
            info!("{}", "=".repeat(80));
        }

        // Step 5: Infer document type from extraction results
        let inferred_doc_type = Self::infer_document_type(&extraction_results);
        info!(
            "Inferred document type from extraction: {:?}",
            inferred_doc_type
        );

        // Print extracted JSON for testing/debugging
        info!(
            "📊 EXTRACTED JSON (Inferred Document Type: {:?}):",
            inferred_doc_type
        );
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

        // Step 6: Store merged extraction result in SurrealDB
        info!(
            "Storing merged extraction result in SurrealDB for document {}",
            document_id
        );
        if let Err(e) = self
            .document_db
            .store_extraction_results(document_id, vec![merged_extraction.clone()])
            .await
        {
            warn!(
                "Failed to store extraction results in DB (but extraction was successful): {}",
                e
            );
        }

        // OPTIMIZATION: Store covenants, collaterals, and credit agreements in background task (async, non-blocking)
        // This prevents covenant/collateral/credit agreement processing from blocking the extraction pipeline
        info!(
            "Spawning background task to store covenants, collaterals, and credit agreements for document {}",
            document_id
        );
        let doc_id_for_background_task = *document_id;
        let document_db_for_background_task = self.document_db.clone();
        let arda_api_for_background_task = self.arda_api.clone();
        let extraction_results_for_background_task = vec![merged_extraction.clone()];

        tokio::spawn(async move {
            info!(
                "Background task: Storing covenants, collaterals, and credit agreements for document {}",
                doc_id_for_background_task
            );
            if let Ok(Some(doc)) = document_db_for_background_task
                .get_document(&doc_id_for_background_task)
                .await
            {
                // Store covenants
                match document_db_for_background_task
                    .store_covenants(
                        &doc_id_for_background_task,
                        &doc.user_id,
                        &extraction_results_for_background_task,
                    )
                    .await
                {
                    Ok(count) => {
                        info!(
                            "Background task: Stored {} covenants for document {}",
                            count, doc_id_for_background_task
                        );
                    }
                    Err(e) => {
                        warn!(
                            "Background task: Failed to store covenants for {} (non-critical): {}",
                            doc_id_for_background_task, e
                        );
                    }
                }

                // Store collaterals
                match document_db_for_background_task
                    .store_collaterals(
                        &doc_id_for_background_task,
                        &doc.user_id,
                        &extraction_results_for_background_task,
                    )
                    .await
                {
                    Ok((count, collateral_items)) => {
                        info!(
                            "Background task: Stored {} collateral packages for document {}",
                            count, doc_id_for_background_task
                        );

                        // Insert collaterals into credit server for double pledge detection
                        if !collateral_items.is_empty() {
                            info!(
                                "Background task: Inserting {} collateral items into credit server for document {}",
                                collateral_items.len(), doc_id_for_background_task
                            );

                            // Convert collateral items to API requests
                            let api_requests: Vec<_> = collateral_items
                                .iter()
                                .map(|item| item.to_api_request())
                                .collect();

                            // Use batch API for efficiency
                            match arda_api_for_background_task
                                .create_collateral_batch(api_requests)
                                .await
                            {
                                Ok(batch_response) => {
                                    info!(
                                        "Background task: Successfully inserted {} collateral items into credit server ({} succeeded, {} failed) for document {}",
                                        batch_response.total,
                                        batch_response.success_count,
                                        batch_response.error_count,
                                        doc_id_for_background_task
                                    );
                                    if batch_response.error_count > 0 {
                                        warn!(
                                            "Background task: Some collateral items failed to insert into credit server for document {}: {:?}",
                                            doc_id_for_background_task,
                                            batch_response.errors
                                        );
                                    }
                                }
                                Err(e) => {
                                    warn!(
                                        "Background task: Failed to insert collaterals into credit server for document {} (non-critical): {}",
                                        doc_id_for_background_task, e
                                    );
                                }
                            }
                        }
                    }
                    Err(e) => {
                        warn!(
                            "Background task: Failed to store collaterals for {} (non-critical): {}",
                            doc_id_for_background_task, e
                        );
                    }
                }

                // Store credit agreements
                match document_db_for_background_task
                    .store_credit_agreements(
                        &doc_id_for_background_task,
                        &doc.user_id,
                        &extraction_results_for_background_task,
                    )
                    .await
                {
                    Ok(count) => {
                        info!(
                            "Background task: Stored {} credit agreements for document {}",
                            count, doc_id_for_background_task
                        );
                    }
                    Err(e) => {
                        warn!(
                            "Background task: Failed to store credit agreements for {} (non-critical): {}",
                            doc_id_for_background_task, e
                        );
                    }
                }
            } else {
                warn!(
                    "Background task: Could not retrieve document {} for covenant/collateral/credit agreement storage - skipping",
                    doc_id_for_background_task
                );
            }
        });

        // Step 6: Set status to PendingUserReview - user must confirm before ARDA insertion
        info!("⏸️  Extraction complete - awaiting user review and confirmation");
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::PendingUserReview)
            .await
        {
            warn!(
                "Failed to update document status to PendingUserReview (continuing anyway): {}",
                e
            );
        }

        // Update progress to show extraction is complete (100% - awaiting user confirmation)
        if let Ok(Some(doc)) = self.document_db.get_document(document_id).await {
            if let Some(progress_json) = doc.progress {
                if let Ok(mut progress) = serde_json::from_value::<
                    crate::models::progress::ProcessingProgress,
                >(progress_json)
                {
                    progress.mark_complete();
                    progress.current_step = "Ready for Review".to_string();
                    progress.current_operation =
                        Some("Automated processing complete - awaiting user review".to_string());
                    let _ = self
                        .document_db
                        .update_progress(document_id, &progress)
                        .await;
                }
            }
        }

        info!(
            "✅ Extraction pipeline completed - awaiting user confirmation for document {}",
            document_id
        );

        Ok(())
    }

    /// Confirm extraction and insert into PostgreSQL via ARDA Credit Server
    ///
    /// Skip insertion and mark document as complete (for testing)
    ///
    /// This method skips the PostgreSQL insertion step and directly marks
    /// the document as complete. Useful for testing the UI without actually
    /// inserting data.
    pub async fn skip_insertion(&self, document_id: &Uuid) -> Result<(), AppError> {
        info!(
            "Skipping insertion for document {} (testing mode)",
            document_id
        );

        // Get document record to verify it exists
        let record = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| {
                error!("Document not found: {}", document_id);
                AppError::InvalidFile(format!("Document not found: {}", document_id))
            })?;

        // Check if document is in PendingUserReview or Failed status (allow retry from failed)
        if record.status != "pending_user_review" && record.status != "failed" {
            error!(
                "Document {} is not in pending_user_review or failed status (current: {})",
                document_id, record.status
            );
            return Err(AppError::ValidationError(format!(
                "Document must be in pending_user_review or failed status to skip. Current status: {}",
                record.status
            )));
        }

        // Update status to Complete without inserting data
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::Complete)
            .await
        {
            error!("Failed to update document status to Complete: {}", e);
            return Err(e);
        }

        // Mark progress as 100% complete (create if doesn't exist)
        let mut progress = record
            .progress
            .and_then(|p| {
                serde_json::from_value::<crate::models::progress::ProcessingProgress>(p).ok()
            })
            .unwrap_or_else(crate::models::progress::ProcessingProgress::new);

        progress.mark_complete();
        let _ = self
            .document_db
            .update_progress(document_id, &progress)
            .await;

        info!(
            "✅ Document {} marked as complete (insertion skipped)",
            document_id
        );

        Ok(())
    }

    /// Called after user reviews and confirms the extraction results.
    /// This method retrieves the stored extraction results and inserts them into PostgreSQL.
    pub async fn confirm_and_insert_extraction(&self, document_id: &Uuid) -> Result<(), AppError> {
        info!(
            "User confirmed extraction for document {} - proceeding with PostgreSQL insertion",
            document_id
        );

        // Get document record to retrieve extraction results and document type
        let record = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| {
                error!("Document not found: {}", document_id);
                AppError::InvalidFile(format!("Document not found: {}", document_id))
            })?;

        // Check if document is in PendingUserReview or Failed status (allow retry from failed)
        if record.status != "pending_user_review" && record.status != "failed" {
            error!(
                "Document {} is not in pending_user_review or failed status (current: {})",
                document_id, record.status
            );
            return Err(AppError::ValidationError(format!(
                "Document must be in pending_user_review or failed status to confirm extraction. Current status: {}",
                record.status
            )));
        }

        // If retrying from failed status, reset to pending_user_review first
        if record.status == "failed" {
            info!(
                "Retrying insertion for previously failed document {}",
                document_id
            );
            if let Err(e) = self
                .document_db
                .update_status(document_id, PipelineStatus::PendingUserReview)
                .await
            {
                warn!("Failed to reset status to PendingUserReview: {}", e);
            }
        }

        // Get extraction results
        let extraction_results = record.extraction_results.ok_or_else(|| {
            error!("No extraction results found for document {}", document_id);
            AppError::ValidationError(
                "No extraction results available for this document".to_string(),
            )
        })?;

        // Infer document type from extraction results
        let inferred_doc_type = Self::infer_document_type(&extraction_results);
        info!("Inferred document type: {:?}", inferred_doc_type);

        // Update status to Inserting
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::Inserting)
            .await
        {
            warn!("Failed to update status to Inserting: {}", e);
        }

        // Insert into PostgreSQL via ARDA Credit Server
        info!(
            "💾 Inserting confirmed data into PostgreSQL for document {}",
            document_id
        );
        if let Err(e) = self
            .insert_into_postgres(document_id, &extraction_results, inferred_doc_type)
            .await
        {
            error!("Failed to insert into PostgreSQL: {}", e);
            // Update status to reflect PostgreSQL insertion failure
            if let Err(db_err) = self
                .document_db
                .record_error(
                    document_id,
                    format!("PostgreSQL insertion failed: {}", e),
                    PipelineStatus::Failed,
                )
                .await
            {
                error!("Failed to record PostgreSQL error in database: {}", db_err);
            }
            return Err(e);
        }

        // Update status to Complete after successful PostgreSQL insertion
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::Complete)
            .await
        {
            warn!(
                "Failed to update document status to Complete (continuing anyway): {}",
                e
            );
        }

        // Mark progress as 100% complete (create if doesn't exist)
        if let Ok(Some(doc)) = self.document_db.get_document(document_id).await {
            let mut progress = doc
                .progress
                .and_then(|p| {
                    serde_json::from_value::<crate::models::progress::ProcessingProgress>(p).ok()
                })
                .unwrap_or_else(crate::models::progress::ProcessingProgress::new);

            progress.mark_complete();
            let _ = self
                .document_db
                .update_progress(document_id, &progress)
                .await;
        }

        info!(
            "✅ Extraction confirmed and inserted successfully for document {}",
            document_id
        );

        Ok(())
    }

    /// Process embeddings from OCR text
    ///
    /// Splits text into chunks, generates embeddings, and stores them in SurrealDB.
    async fn process_embeddings(&self, document_id: &Uuid, ocr_text: &str) -> Result<(), AppError> {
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
            .embedding_client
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
            // Check for doc_type in extraction JSON
            if let Some(doc_type_str) = result.extraction.get("doc_type").and_then(|v| v.as_str()) {
                if !doc_type_str.is_empty() {
                    *type_counts.entry(doc_type_str.to_string()).or_insert(0) += 1;
                }
            }
        }

        // Define priority order for document types (higher = more specific)
        let get_priority = |doc_type_str: &str| -> u8 {
            match DocumentType::from_str(doc_type_str).ok() {
                Some(DocumentType::CreditAgreement) => 10,
                Some(DocumentType::FeeLetter) => 10,
                Some(DocumentType::SecurityAgreement) => 10,
                Some(DocumentType::Guaranty) => 10,
                Some(DocumentType::Assignment) => 10,
                Some(DocumentType::Participation) => 10,
                Some(DocumentType::LegalOpinion) => 10,
                Some(DocumentType::Generic) => 1, // Low priority for generic
                None => 0,                        // Unmapped types get lowest priority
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

            if let Ok(doc_type) = DocumentType::from_str(&doc_type_str) {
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
        info!(
            "Inserting data for document {} (type: {:?})",
            document_id, document_type
        );

        // Skip insertion for generic documents
        if document_type == DocumentType::Generic {
            info!("Skipping PostgreSQL insertion for generic document type");
            return Ok(());
        }

        // Transform extraction data to document-specific API request
        use crate::models::taxonomy::TaxonomyDocument;
        use crate::services::extraction_transformer::ExtractionTransformer;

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
                self.arda_api
                    .create_assignment_assumption_agreement(request)
                    .await?
            }
            TaxonomyDocument::ParticipationAgreement(request) => {
                info!("Creating participation agreement in ARDA Credit Server");
                self.arda_api
                    .create_participation_agreement(request)
                    .await?
            }
            TaxonomyDocument::LegalOpinion(request) => {
                info!("Creating legal opinion in ARDA Credit Server");
                self.arda_api.create_legal_opinion(request).await?
            }
            TaxonomyDocument::AccountControlAgreement(request) => {
                info!("Creating account control agreement in ARDA Credit Server");
                self.arda_api
                    .create_account_control_agreement(request)
                    .await?
            }
            TaxonomyDocument::UccFinancingStatement(request) => {
                info!("Creating UCC financing statement in ARDA Credit Server");
                self.arda_api
                    .create_ucc_financing_statement(request)
                    .await?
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

    /// Extract deal-level information from document text
    ///
    /// This extracts high-level deal metadata (originator, investor, amounts, rates, etc.)
    /// in parallel with the regular taxonomy extraction. Results are stored for user review.
    pub async fn extract_deal_from_pdf(
        &self,
        document_id: &Uuid,
        ocr_text: &str,
    ) -> Result<(), AppError> {
        info!(
            "Extracting deal-level information for document {}",
            document_id
        );

        // Get document to extract filename for classification
        let document = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Document {} not found", document_id)))?;
        let filename = document.filename.clone();

        // Preprocess text
        let cleaned_text = self.text_preprocessor.preprocess(ocr_text);

        // Classify document for project selection
        let ocr_preview = truncate_safe(&cleaned_text, 2000);
        let classification = self.document_classifier.classify(&filename, ocr_preview);

        // Get project ID for the classified type
        let project_id = self
            .nuextract_config
            .project_ids
            .get_project_id(classification.document_type);

        info!(
            "Deal extraction using project: {} for document type: {:?}",
            project_id, classification.document_type
        );

        // Split into sections (like taxonomy extraction)
        let all_sections = self.text_preprocessor.split_into_sections(&cleaned_text);

        // Process first 3 sections only (cover page, parties, key terms)
        // This avoids sending 100+ pages to NuExtract which exceeds context limits
        let relevant_sections: Vec<String> = all_sections.into_iter().take(3).collect();

        info!(
            "Processing first {} sections for deal extraction (instead of full document)",
            relevant_sections.len()
        );

        // Extract deal information from sections using NuExtract
        // Handle errors gracefully - if NuExtract fails, we'll fall back to taxonomy mapping
        let extraction_results = match self
            .extract_client
            .extract_batch(&relevant_sections, project_id)
            .await
        {
            Ok(results) => results,
            Err(e) => {
                warn!(
                    "NuExtract deal extraction failed: {} - will fall back to taxonomy mapping",
                    e
                );
                // Return empty results to trigger taxonomy mapping fallback
                Vec::new()
            }
        };

        // Merge extraction results from multiple sections
        let mut deal_extraction = self.merge_deal_extractions(extraction_results)?;

        // If extraction is still empty, try to populate from taxonomy extraction
        if deal_extraction.is_empty() {
            info!("Deal extraction empty - attempting to map from taxonomy extraction");
            self.map_taxonomy_to_deal(document_id, &mut deal_extraction)
                .await?;
        }

        // Apply business rules to deal extraction

        // Rule: If no investor is specified, assume originator is also the investor
        if deal_extraction.investor_name.is_none()
            || deal_extraction
                .investor_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(false)
        {
            if let Some(ref originator) = deal_extraction.originator_name {
                if !originator.trim().is_empty() {
                    info!(
                        "No investor found, using originator as investor: {}",
                        originator
                    );
                    deal_extraction.investor_name = Some(originator.clone());
                }
            }
        }

        // Validate critical fields
        let mut validation_warnings = Vec::new();

        if deal_extraction.borrower_name.is_none()
            || deal_extraction
                .borrower_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            warn!("⚠️ No borrower name extracted for document {}", document_id);
            validation_warnings.push("Missing borrower name");
        }

        if deal_extraction.originator_name.is_none()
            || deal_extraction
                .originator_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            warn!(
                "⚠️ No originator name extracted for document {}",
                document_id
            );
            validation_warnings.push("Missing originator name");
        }

        if deal_extraction.principal_amount.is_none()
            || deal_extraction
                .principal_amount
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            warn!(
                "⚠️ No principal amount extracted for document {}",
                document_id
            );
            validation_warnings.push("Missing principal amount");
        }

        if !validation_warnings.is_empty() {
            warn!(
                "Deal extraction incomplete: {} issues found",
                validation_warnings.len()
            );
        } else {
            info!("✅ Deal extraction validation passed - all critical fields present");
        }

        // Store the deal extraction
        let stored = crate::models::deal_extraction::StoredDealExtraction {
            document_id: *document_id,
            deal: deal_extraction,
            extracted_at: chrono::Utc::now(),
            confirmed: false,
            loan_tape_id: None,
        };

        let stored_json = serde_json::to_value(&stored).map_err(|e| {
            error!("Failed to serialize deal extraction: {}", e);
            AppError::InternalError(format!("Failed to serialize deal extraction: {}", e))
        })?;

        self.document_db
            .store_deal_extraction(document_id, stored_json)
            .await?;

        info!("✅ Deal extraction completed for document {}", document_id);

        Ok(())
    }

    /// Merge deal extraction results from multiple sections
    ///
    /// Takes extraction results from multiple document sections and combines them
    /// into a single DealExtractionResult, prioritizing earlier sections.
    fn merge_deal_extractions(
        &self,
        extraction_results: Vec<crate::models::extraction::ExtractionResult>,
    ) -> Result<crate::models::deal_extraction::DealExtractionResult, AppError> {
        let mut merged = crate::models::deal_extraction::DealExtractionResult::default();

        info!(
            "Merging deal extraction from {} sections",
            extraction_results.len()
        );

        for (idx, result) in extraction_results.iter().enumerate() {
            // Try to parse deal data from this section's extraction
            let section_deal: crate::models::deal_extraction::DealExtractionResult = if !result
                .extraction
                .is_null()
            {
                // Try parsing from extraction JSON
                match serde_json::from_value(result.extraction.clone()) {
                    Ok(deal) => {
                        debug!("Parsed deal data from section {} additional_fields", idx);
                        deal
                    }
                    Err(_) => {
                        // Try serializing entire extraction
                        match serde_json::to_value(&result.extraction) {
                            Ok(json) => match serde_json::from_value(json) {
                                Ok(deal) => {
                                    debug!("Parsed deal data from section {} full extraction", idx);
                                    deal
                                }
                                Err(_) => {
                                    debug!("No deal data in section {}", idx);
                                    continue;
                                }
                            },
                            Err(_) => continue,
                        }
                    }
                }
            } else {
                debug!("Section {} has no additional_fields", idx);
                continue;
            };

            // Merge this section's data into the combined result
            merged.merge_with(&section_deal);
        }

        if merged.is_empty() {
            warn!("All sections returned empty deal extraction");
        } else {
            info!("Successfully merged deal extraction from sections");
        }

        Ok(merged)
    }

    /// Map taxonomy extraction results to deal fields as fallback
    ///
    /// When deal extraction fails/returns empty, this method populates deal fields
    /// from the taxonomy extraction's parties and financial_terms arrays.
    /// This provides semantic mapping: "Administrative Agent" → originator, "Lender" → originator, etc.
    async fn map_taxonomy_to_deal(
        &self,
        document_id: &Uuid,
        deal_extraction: &mut crate::models::deal_extraction::DealExtractionResult,
    ) -> Result<(), AppError> {
        info!(
            "Mapping taxonomy extraction results to deal fields for document {}",
            document_id
        );

        // Get the document record with taxonomy extraction
        let record = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| {
                error!("Document not found: {}", document_id);
                AppError::NotFound(format!("Document not found: {}", document_id))
            })?;

        let taxonomy_results = record.extraction_results.unwrap_or_default();

        if taxonomy_results.is_empty() {
            warn!("No taxonomy extraction results available for mapping");
            return Ok(());
        }

        info!(
            "Found {} taxonomy extraction sections to map from",
            taxonomy_results.len()
        );

        // Map borrower from extraction (top-level or credit_agreement structure)
        if deal_extraction.borrower_name.is_none() {
            for result in &taxonomy_results {
                // Try top-level borrower first (new format)
                if let Some(borrower) = result
                    .extraction
                    .get("borrower")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty() && s != "Unknown Borrower")
                {
                    deal_extraction.borrower_name = Some(borrower);
                    deal_extraction.borrower_confidence =
                        crate::models::deal_extraction::ConfidenceLevel::High;
                    break;
                }

                // Fall back to credit_agreement.borrower (legacy format)
                if let Some(credit_agreement) = result.extraction.get("credit_agreement") {
                    if let Some(borrower) = credit_agreement
                        .get("borrower")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .filter(|s| !s.is_empty() && s != "Unknown Borrower")
                    {
                        deal_extraction.borrower_name = Some(borrower);
                        deal_extraction.borrower_confidence =
                            crate::models::deal_extraction::ConfidenceLevel::High;
                        break;
                    }
                }
            }

            if let Some(ref borrower_name) = deal_extraction.borrower_name {
                info!("Mapped borrower from extraction: {}", borrower_name);
            }
        }

        // Map originator (lender) - semantic understanding of lender roles with confidence scoring
        if deal_extraction.originator_name.is_none() {
            // Priority order for originator roles (expanded comprehensive list)
            let originator_roles = [
                (
                    "administrative agent",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "facility agent",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "collateral agent",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "security agent",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "lead lender",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "issuing lender",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "issuing bank",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "l/c issuer",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "letter of credit issuer",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "swingline lender",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "fronting lender",
                    crate::models::deal_extraction::ConfidenceLevel::High,
                ),
                (
                    "facility administrator",
                    crate::models::deal_extraction::ConfidenceLevel::Medium,
                ),
                (
                    "loan administrator",
                    crate::models::deal_extraction::ConfidenceLevel::Medium,
                ),
                (
                    "syndication agent",
                    crate::models::deal_extraction::ConfidenceLevel::Medium,
                ),
                (
                    "documentation agent",
                    crate::models::deal_extraction::ConfidenceLevel::Medium,
                ),
                (
                    "lender",
                    crate::models::deal_extraction::ConfidenceLevel::Medium,
                ),
                (
                    "agent",
                    crate::models::deal_extraction::ConfidenceLevel::Low,
                ),
            ];

            let mut candidates: Vec<(
                String,
                &str,
                crate::models::deal_extraction::ConfidenceLevel,
            )> = Vec::new();

            for (role_pattern, confidence) in &originator_roles {
                for result in &taxonomy_results {
                    // Try top-level lender first (new format)
                    if let Some(lender) = result
                        .extraction
                        .get("lender")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .filter(|s| !s.is_empty() && s != "Unknown Lender")
                    {
                        candidates.push((lender, role_pattern, *confidence));
                    }

                    // Fall back to credit_agreement.lender (legacy format)
                    if let Some(credit_agreement) = result.extraction.get("credit_agreement") {
                        if let Some(lender) = credit_agreement
                            .get("lender")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                            .filter(|s| !s.is_empty() && s != "Unknown Lender")
                        {
                            candidates.push((lender, role_pattern, *confidence));
                        }
                    }
                }
                // Break after first match (highest priority)
                if !candidates.is_empty() {
                    break;
                }
            }

            if !candidates.is_empty() {
                let (originator_name, matched_role, confidence) = &candidates[0];
                deal_extraction.originator_name = Some(originator_name.clone());
                deal_extraction.originator_confidence = *confidence;
                info!(
                    "Mapped originator from taxonomy role '{}': {} (confidence: {:?})",
                    matched_role, originator_name, confidence
                );

                // Warn if multiple candidates found at same priority level
                if candidates.len() > 1 {
                    let warning = format!(
                        "Multiple originator candidates found with role '{}' ({}). Using: {}",
                        matched_role,
                        candidates.len(),
                        originator_name
                    );
                    deal_extraction.add_warning(warning.clone());
                    warn!("{}", warning);
                    deal_extraction.originator_confidence =
                        crate::models::deal_extraction::ConfidenceLevel::Ambiguous;
                }
            }
        }

        // Map investor (Lead Arranger/Book Runner)
        // Note: With new JSON structure, investor would be in credit_agreement.investor field
        // Legacy party-based extraction is no longer available in the new schema

        // Map principal amount from facility_amount
        if deal_extraction.principal_amount.is_none() {
            for result in &taxonomy_results {
                // Try top-level facility_amount first (new format)
                if let Some(amount) = result.extraction.get("facility_amount") {
                    let amount_str = if let Some(num) = amount.as_f64() {
                        format!("{}", num)
                    } else if let Some(num) = amount.as_i64() {
                        format!("{}", num)
                    } else if let Some(s) = amount.as_str() {
                        s.to_string()
                    } else {
                        continue;
                    };

                    if !amount_str.is_empty() {
                        deal_extraction.principal_amount = Some(amount_str);
                        info!(
                            "Mapped principal amount from facility_amount: {}",
                            deal_extraction.principal_amount.as_ref().unwrap()
                        );
                        break;
                    }
                }

                // Fall back to credit_agreement.facility_amount (legacy format)
                if let Some(credit_agreement) = result.extraction.get("credit_agreement") {
                    if let Some(amount) = credit_agreement.get("facility_amount") {
                        let amount_str = if let Some(num) = amount.as_f64() {
                            format!("{}", num)
                        } else if let Some(num) = amount.as_i64() {
                            format!("{}", num)
                        } else if let Some(s) = amount.as_str() {
                            s.to_string()
                        } else {
                            continue;
                        };

                        if !amount_str.is_empty() {
                            deal_extraction.principal_amount = Some(amount_str);
                            info!(
                                "Mapped principal amount from credit_agreement.facility_amount: {}",
                                deal_extraction.principal_amount.as_ref().unwrap()
                            );
                            break;
                        }
                    }
                }
            }
        }

        // Map interest rate
        // Note: With new JSON structure, interest rate would be in credit_agreement.interest_rate
        // This legacy mapping logic is disabled as the new structure handles this differently
        if deal_extraction.interest_rate.is_none() {
            // Disabled - financial_terms not in new JSON structure
        }

        // Log mapping results
        let mapped_fields = [
            deal_extraction.borrower_name.is_some(),
            deal_extraction.originator_name.is_some(),
            deal_extraction.investor_name.is_some(),
            deal_extraction.principal_amount.is_some(),
            deal_extraction.interest_rate.is_some(),
        ]
        .iter()
        .filter(|&&x| x)
        .count();

        info!(
            "Taxonomy mapping completed: {} fields populated",
            mapped_fields
        );

        Ok(())
    }

    /// Get stored deal extraction results for a document
    pub async fn get_deal_extraction(
        &self,
        document_id: &Uuid,
    ) -> Result<Option<crate::models::deal_extraction::StoredDealExtraction>, AppError> {
        debug!("Getting deal extraction for document {}", document_id);

        let record = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| {
                error!("Document not found: {}", document_id);
                AppError::NotFound(format!("Document not found: {}", document_id))
            })?;

        if let Some(deal_extraction_json) = record.deal_extraction {
            let stored: crate::models::deal_extraction::StoredDealExtraction =
                serde_json::from_value(deal_extraction_json).map_err(|e| {
                    error!("Failed to parse stored deal extraction: {}", e);
                    AppError::InternalError(format!("Failed to parse deal extraction: {}", e))
                })?;

            Ok(Some(stored))
        } else {
            Ok(None)
        }
    }

    /// Confirm deal review and mark document as complete
    ///
    /// This method is called when the user confirms a deal after review.
    /// Since the frontend creates deals directly with the ARDA Credit Server,
    /// this endpoint only needs to:
    /// 1. Mark the document as complete
    /// 2. Clean up the deal extraction data
    pub async fn confirm_deal(&self, document_id: &Uuid) -> Result<(), AppError> {
        info!(
            "Confirming deal review for document {} (marking as complete)",
            document_id
        );

        // Get document record to verify it exists
        let record = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| {
                error!("Document not found: {}", document_id);
                AppError::InvalidFile(format!("Document not found: {}", document_id))
            })?;

        // Check if document is in PendingUserReview or Failed status (allow retry from failed)
        if record.status != "pending_user_review" && record.status != "failed" {
            error!(
                "Document {} is not in pending_user_review or failed status (current: {})",
                document_id, record.status
            );
            return Err(AppError::ValidationError(format!(
                "Document must be in pending_user_review or failed status to confirm. Current status: {}",
                record.status
            )));
        }

        // Clear deal extraction data from database
        if let Err(e) = self.document_db.clear_deal_extraction(document_id).await {
            warn!(
                "Failed to clear deal extraction data (continuing anyway): {}",
                e
            );
        }

        // Update status to Complete
        if let Err(e) = self
            .document_db
            .update_status(document_id, PipelineStatus::Complete)
            .await
        {
            error!("Failed to update document status to Complete: {}", e);
            return Err(e);
        }

        // Mark progress as 100% complete
        if let Some(progress_json) = record.progress {
            if let Ok(mut progress) =
                serde_json::from_value::<crate::models::progress::ProcessingProgress>(progress_json)
            {
                progress.mark_complete();
                let _ = self
                    .document_db
                    .update_progress(document_id, &progress)
                    .await;
            }
        }

        info!(
            "✅ Deal confirmed and document {} marked as complete",
            document_id
        );

        Ok(())
    }

    /// Re-extract document from existing OCR text
    ///
    /// This method is useful for testing extraction template improvements
    /// without re-running OCR. It reuses the existing OCR text and re-runs
    /// preprocessing, section detection, and extraction.
    pub async fn reextract_from_ocr(
        &self,
        document_id: &Uuid,
        override_doc_type: Option<DocumentType>,
    ) -> Result<usize, AppError> {
        info!(
            "Re-extracting document {} from existing OCR text",
            document_id
        );

        // Get document and OCR text
        let document = self
            .document_db
            .get_document(document_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("Document {} not found", document_id)))?;

        let ocr_text = document.ocr_text.as_ref().ok_or_else(|| {
            AppError::ValidationError("Document has no OCR text to re-extract from".to_string())
        })?;

        if ocr_text.trim().is_empty() {
            return Err(AppError::ValidationError(
                "Document OCR text is empty".to_string(),
            ));
        }

        info!(
            "Re-extracting from {} characters of OCR text",
            ocr_text.len()
        );

        // Run text preprocessing
        let preprocessed_text = self.text_preprocessor.preprocess(ocr_text);
        info!(
            "Preprocessed: {} chars -> {} chars",
            ocr_text.len(),
            preprocessed_text.len()
        );

        // Determine document type
        let doc_type = if let Some(override_type) = override_doc_type {
            info!("Using override document type: {:?}", override_type);
            override_type
        } else {
            // Classify from filename and OCR preview
            let ocr_preview = truncate_safe(&preprocessed_text, 2000);
            let classification = self
                .document_classifier
                .classify(&document.filename, ocr_preview);
            info!(
                "Classified as {:?} (confidence: {:?})",
                classification.document_type, classification.confidence
            );
            classification.document_type
        };

        // Get project ID for document type
        let project_id = self.nuextract_config.project_ids.get_project_id(doc_type);
        info!(
            "Using project: {} for document type: {:?}",
            project_id, doc_type
        );

        // Split into sections
        let sections = self
            .text_preprocessor
            .split_into_sections(&preprocessed_text);
        info!("Split into {} sections", sections.len());

        // Run extraction with classified/overridden document type
        info!("Starting extraction with {:?} project", doc_type);
        let extraction_results = self
            .extract_client
            .extract_batch(&sections, project_id)
            .await?;

        info!("Extraction complete: {} results", extraction_results.len());

        // Check if any collateral was extracted from the Generic project
        let has_collateral = extraction_results.iter().any(|result| {
            result
                .extraction
                .as_object()
                .and_then(|obj| obj.get("collateral_package"))
                .is_some()
        });

        let extraction_results = if !has_collateral && doc_type == DocumentType::Generic {
            info!("No collateral found with Generic project, retrying with SecurityAgreement project for better collateral extraction");

            // Get project ID for SecurityAgreement
            let security_project_id = self
                .nuextract_config
                .project_ids
                .get_project_id(DocumentType::SecurityAgreement);

            // Retry with SecurityAgreement project specifically for collateral
            let security_results = self
                .extract_client
                .extract_batch(&sections, security_project_id)
                .await?;

            info!(
                "SecurityAgreement template extraction complete: {} results",
                security_results.len()
            );

            // Store the new results
            self.document_db
                .store_extraction_results(document_id, security_results.clone())
                .await?;

            security_results
        } else {
            // Store the original results
            self.document_db
                .store_extraction_results(document_id, extraction_results.clone())
                .await?;

            extraction_results
        };

        // OPTIMIZATION: Store covenants and collaterals asynchronously in background
        let doc_id_for_background_task = *document_id;
        let user_id_for_background_task = document.user_id.clone();
        let document_db_for_background_task = self.document_db.clone();
        let arda_api_for_background_task = self.arda_api.clone();
        let extraction_results_for_background_task = extraction_results.clone();

        tokio::spawn(async move {
            info!(
                "Background task: Storing covenants and collaterals for re-extracted document {}",
                doc_id_for_background_task
            );

            // Store covenants
            match document_db_for_background_task
                .store_covenants(
                    &doc_id_for_background_task,
                    &user_id_for_background_task,
                    &extraction_results_for_background_task,
                )
                .await
            {
                Ok(count) => {
                    info!(
                        "Background task: Stored {} covenants for re-extracted document {}",
                        count, doc_id_for_background_task
                    );
                }
                Err(e) => {
                    warn!(
                        "Background task: Failed to store covenants for re-extracted document {}: {}",
                        doc_id_for_background_task, e
                    );
                }
            }

            // Store collaterals
            match document_db_for_background_task
                .store_collaterals(
                    &doc_id_for_background_task,
                    &user_id_for_background_task,
                    &extraction_results_for_background_task,
                )
                .await
            {
                Ok((count, collateral_items)) => {
                    info!(
                        "Background task: Stored {} collateral packages for re-extracted document {}",
                        count, doc_id_for_background_task
                    );

                    // Insert collaterals into credit server for double pledge detection
                    if !collateral_items.is_empty() {
                        info!(
                            "Background task: Inserting {} collateral items into credit server for re-extracted document {}",
                            collateral_items.len(), doc_id_for_background_task
                        );

                        // Convert collateral items to API requests
                        let api_requests: Vec<_> = collateral_items
                            .iter()
                            .map(|item| item.to_api_request())
                            .collect();

                        // Use batch API for efficiency
                        match arda_api_for_background_task
                            .create_collateral_batch(api_requests)
                            .await
                        {
                            Ok(batch_response) => {
                                info!(
                                    "Background task: Successfully inserted {} collateral items into credit server ({} succeeded, {} failed) for re-extracted document {}",
                                    batch_response.total,
                                    batch_response.success_count,
                                    batch_response.error_count,
                                    doc_id_for_background_task
                                );
                                if batch_response.error_count > 0 {
                                    warn!(
                                        "Background task: Some collateral items failed to insert into credit server for re-extracted document {}: {:?}",
                                        doc_id_for_background_task,
                                        batch_response.errors
                                    );
                                }
                            }
                            Err(e) => {
                                warn!(
                                    "Background task: Failed to insert collaterals into credit server for re-extracted document {} (non-critical): {}",
                                    doc_id_for_background_task, e
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    warn!(
                        "Background task: Failed to store collaterals for re-extracted document {}: {}",
                        doc_id_for_background_task, e
                    );
                }
            }
        });

        info!("Re-extraction complete (covenant and collateral storage running in background)");

        Ok(extraction_results.len())
    }

    /// Extract from multiple NuExtract projects in parallel
    ///
    /// This is useful for Credit Agreements which need both main extraction
    /// and collateral/covenant extraction from different projects.
    ///
    /// # Arguments
    /// * `sections` - Document sections to extract from
    /// * `project_ids` - NuExtract project IDs to call (processed in parallel)
    ///
    /// # Returns
    /// Vector of extraction results, one Vec per project (parallel results)
    async fn extract_multi_project(
        &self,
        sections: &[String],
        project_ids: &[&str],
    ) -> Result<Vec<Vec<ExtractionResult>>, AppError> {
        info!(
            "Multi-project parallel extraction: {} projects × {} sections",
            project_ids.len(),
            sections.len()
        );

        // Create futures for each project (all projects run in parallel)
        let project_futures: Vec<_> = project_ids
            .iter()
            .enumerate()
            .map(|(proj_idx, project_id)| {
                let client = self.extract_client.clone();
                let sections = sections.to_vec();
                let project_id = project_id.to_string();

                async move {
                    info!(
                        "Starting extraction for project {} ({}/{}) with {} sections",
                        project_id,
                        proj_idx + 1,
                        project_ids.len(),
                        sections.len()
                    );

                    let result = client.extract_batch(&sections, &project_id).await;

                    if let Ok(ref results) = result {
                        info!(
                            "✓ Project {} extraction complete: {}/{} sections successful",
                            project_id,
                            results.len(),
                            sections.len()
                        );
                    } else if let Err(ref e) = result {
                        warn!("✗ Project {} extraction failed: {}", project_id, e);
                    }

                    result
                }
            })
            .collect();

        // Execute all project extractions in parallel
        let results = join_all(project_futures).await;

        // Collect successful results
        let successful: Vec<Vec<ExtractionResult>> =
            results.into_iter().filter_map(|r| r.ok()).collect();

        if successful.is_empty() {
            error!(
                "All multi-project extractions failed for {} projects",
                project_ids.len()
            );
            return Err(AppError::ExternalApiError(
                "All multi-project extractions failed".to_string(),
            ));
        }

        info!(
            "Multi-project extraction completed: {}/{} projects successful",
            successful.len(),
            project_ids.len()
        );

        Ok(successful)
    }

    /// Merge results from multiple NuExtract projects into unified extraction results
    ///
    /// When extracting from multiple projects (e.g., credit_agreement + collateral),
    /// this merges the JSON from each project into a single extraction result per section.
    ///
    /// # Arguments
    /// * `project_results` - Results grouped by project (outer Vec = projects, inner Vec = sections)
    ///
    /// # Returns
    /// Merged results (one per section with combined data from all projects)
    fn merge_multi_project_results(
        project_results: Vec<Vec<ExtractionResult>>,
    ) -> Vec<ExtractionResult> {
        if project_results.is_empty() {
            return Vec::new();
        }

        let section_count = project_results[0].len();
        info!(
            "Merging {} sections from {} projects",
            section_count,
            project_results.len()
        );

        let mut merged = Vec::new();

        for section_idx in 0..section_count {
            // Collect all project results for this section
            let section_results: Vec<&ExtractionResult> = project_results
                .iter()
                .filter_map(|project| project.get(section_idx))
                .collect();

            if section_results.is_empty() {
                warn!("No results for section {} - skipping", section_idx);
                continue;
            }

            // Merge JSON from all projects into single object
            let mut merged_json = serde_json::Map::new();

            for (proj_idx, result) in section_results.iter().enumerate() {
                if let Some(obj) = result.extraction.as_object() {
                    debug!(
                        "Merging {} keys from project {} for section {}",
                        obj.len(),
                        proj_idx,
                        section_idx
                    );

                    for (key, value) in obj {
                        // If key already exists, prefer first project (main extraction)
                        if merged_json.contains_key(key) {
                            debug!(
                                "Key '{}' already exists, keeping first project's value",
                                key
                            );
                        } else {
                            merged_json.insert(key.clone(), value.clone());
                        }
                    }
                }
            }

            // Use first project's metadata and source text as primary
            merged.push(ExtractionResult {
                extraction: Value::Object(merged_json),
                source_text: section_results[0].source_text.clone(),
                metadata: section_results[0].metadata.clone(),
            });
        }

        info!(
            "Merge complete: {} sections with combined data from {} projects",
            merged.len(),
            project_results.len()
        );

        merged
    }

    /// Merge extraction results from multiple document sections into one comprehensive result
    ///
    /// Different sections of a document may contain different information:
    /// - Section 1 might have borrower name
    /// - Section 2 might have lender and facility amount
    /// - Section 3 might have covenants
    ///
    /// This function intelligently merges all sections to create a complete picture.
    fn merge_section_results(section_results: Vec<ExtractionResult>) -> ExtractionResult {
        if section_results.is_empty() {
            return ExtractionResult {
                extraction: Value::Object(serde_json::Map::new()),
                source_text: String::new(),
                metadata: crate::models::extraction::ExtractionMetadata {
                    model_version: None,
                    processing_time_ms: None,
                    confidence: None,
                    warnings: Vec::new(),
                },
            };
        }

        if section_results.len() == 1 {
            return section_results.into_iter().next().unwrap();
        }

        info!(
            "Merging {} sections into comprehensive extraction",
            section_results.len()
        );

        let mut merged_json = serde_json::Map::new();

        // Merge each section's JSON
        for (idx, result) in section_results.iter().enumerate() {
            debug!("Merging section {} of {}", idx + 1, section_results.len());

            if let Some(obj) = result.extraction.as_object() {
                for (key, value) in obj {
                    match merged_json.get(key) {
                        None => {
                            // Key doesn't exist yet - add it
                            merged_json.insert(key.clone(), value.clone());
                        }
                        Some(existing) => {
                            // Key exists - merge intelligently based on type
                            let merged_value = Self::merge_json_values(existing, value, key);
                            merged_json.insert(key.clone(), merged_value);
                        }
                    }
                }
            }
        }

        // Combine all source texts
        let combined_source = section_results
            .iter()
            .map(|r| r.source_text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n---\n\n");

        ExtractionResult {
            extraction: Value::Object(merged_json),
            source_text: combined_source,
            metadata: section_results[0].metadata.clone(),
        }
    }

    /// Intelligently merge two JSON values based on their types
    fn merge_json_values(existing: &Value, new: &Value, key: &str) -> Value {
        match (existing, new) {
            // Both are arrays - concatenate and deduplicate
            (Value::Array(existing_arr), Value::Array(new_arr)) => {
                let mut combined: Vec<Value> = existing_arr.clone();
                for item in new_arr {
                    // For arrays like covenants, don't deduplicate - keep all
                    combined.push(item.clone());
                }
                Value::Array(combined)
            }
            // Both are objects - recursively merge
            (Value::Object(existing_obj), Value::Object(new_obj)) => {
                let mut merged = existing_obj.clone();
                for (k, v) in new_obj {
                    match merged.get(k) {
                        None => {
                            merged.insert(k.clone(), v.clone());
                        }
                        Some(existing_v) => {
                            let merged_v = Self::merge_json_values(existing_v, v, k);
                            merged.insert(k.clone(), merged_v);
                        }
                    }
                }
                Value::Object(merged)
            }
            // Prefer non-null values
            (Value::Null, new_val) => new_val.clone(),
            (existing_val, Value::Null) => existing_val.clone(),
            // For primitives, prefer non-empty strings and first non-null value
            (Value::String(existing_str), Value::String(new_str)) => {
                if existing_str.is_empty() || existing_str == "null" {
                    Value::String(new_str.clone())
                } else {
                    Value::String(existing_str.clone())
                }
            }
            // Otherwise keep existing value (first wins)
            (existing_val, _) => {
                debug!(
                    "Key '{}': keeping existing value (first non-null wins)",
                    key
                );
                existing_val.clone()
            }
        }
    }
}
