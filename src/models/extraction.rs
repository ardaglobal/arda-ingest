use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Result from NuExtract processing
///
/// Contains the raw JSON extraction from NuExtract along with source text
/// and processing metadata. The extraction field contains document-type-specific
/// structured data that matches the schema configured in the corresponding
/// NuExtract project.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionResult {
    /// Raw extracted JSON from NuExtract (document-type-specific structure)
    pub extraction: Value,

    /// Section of text that was processed
    pub source_text: String,

    /// Processing metadata
    pub metadata: ExtractionMetadata,
}

/// Metadata about extraction processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionMetadata {
    /// Model version used
    pub model_version: Option<String>,

    /// Processing time in milliseconds
    pub processing_time_ms: Option<f64>,

    /// Confidence score (if provided)
    pub confidence: Option<f64>,

    /// Any warnings or notices
    #[serde(default)]
    pub warnings: Vec<String>,
}
