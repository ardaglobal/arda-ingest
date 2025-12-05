#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Document processing status in the ingestion pipeline
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PipelineStatus {
    /// Document uploaded to S3
    Uploaded,
    /// OCR processing in progress
    OcrProcessing,
    /// OCR completed successfully
    OcrComplete,
    /// OCR processing failed
    OcrFailed,
    /// Text sectioning in progress
    Sectioning,
    /// NuExtract extraction in progress
    Extracting,
    /// BAML validation in progress
    Validating,
    /// Extraction complete, pending user review and confirmation
    PendingUserReview,
    /// Taxonomy insertion in progress
    Inserting,
    /// Pipeline completed successfully
    Complete,
    /// Pipeline failed at some stage
    Failed,
}

impl PipelineStatus {
    /// Check if the status represents a terminal state (complete or failed)
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            PipelineStatus::Complete | PipelineStatus::Failed | PipelineStatus::OcrFailed
        )
    }

    /// Check if the status represents a processing state
    pub fn is_processing(&self) -> bool {
        matches!(
            self,
            PipelineStatus::OcrProcessing
                | PipelineStatus::Sectioning
                | PipelineStatus::Extracting
                | PipelineStatus::Validating
                | PipelineStatus::Inserting
        )
    }
}

/// OCR result from DeepSeek model on Modal
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrResult {
    /// Extracted text from the document
    pub text: String,

    /// Metadata about the OCR process
    pub metadata: OcrMetadata,
}

/// Metadata returned by OCR processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrMetadata {
    /// Number of pages processed
    pub page_count: Option<usize>,

    /// Language detected
    pub language: Option<String>,

    /// Confidence score (0.0 - 1.0)
    pub confidence: Option<f64>,

    /// Processing time in milliseconds
    pub processing_time_ms: Option<f64>,

    /// Model version used
    pub model_version: Option<String>,

    /// Any warnings or notices from OCR
    pub warnings: Vec<String>,
}

/// Document status response for API
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DocumentStatusResponse {
    /// Document ID
    pub id: String,

    /// Current pipeline status (as string, e.g., "ocr_processing", "sectioning", "complete")
    pub status: String,

    /// Processing progress percentage (0-100)
    pub progress_percentage: u8,

    /// S3 key where document is stored
    pub s3_key: String,

    /// Full S3 URL for accessing the document
    pub s3_url: String,

    /// Original filename
    pub filename: String,

    /// Error message if failed
    pub error_message: Option<String>,

    /// Number of retry attempts
    pub retry_count: u32,

    /// When document was uploaded
    pub created_at: DateTime<Utc>,

    /// Last status update time
    pub updated_at: DateTime<Utc>,

    /// OCR text if available
    pub ocr_text: Option<String>,

    /// OCR metadata if available
    pub ocr_metadata: Option<OcrMetadata>,

    /// Deal tape data if this is a deal tape document
    pub deal_tape_data: Option<serde_json::Value>,

    /// Detailed processing progress information
    pub progress: Option<crate::models::progress::ProcessingProgress>,

    /// Deal extraction data if available (for credit agreements, etc.)
    pub deal_extraction: Option<serde_json::Value>,

    /// Error message from deal extraction if it failed
    pub deal_extraction_error: Option<String>,

    /// Total processing time in seconds (from upload to current state)
    pub total_processing_time_seconds: Option<f64>,
}
