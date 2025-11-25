use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use surrealdb::sql::Thing;

/// Represents an AI-generated suggestion for mapping a CSV column to a standard field
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct FieldMappingSuggestion {
    /// The original CSV column name
    pub source_field: String,
    /// The suggested standard taxonomy field name
    pub target_field: String,
    /// Confidence score from 0.0 to 1.0
    pub confidence: f32,
    /// AI's explanation for why this mapping makes sense
    pub explanation: String,
    /// Sample values from the CSV to help user validate the mapping
    pub sample_values: Vec<String>,
    /// Whether this mapping came from cache (vs. fresh AI inference)
    pub from_cache: bool,
}

/// The complete preview response sent to the UI for user review
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingPreviewResponse {
    /// Unique session ID for this upload (used to apply mappings later)
    pub session_id: String,
    /// Total number of columns in the uploaded CSV
    pub total_columns: usize,
    /// Mappings that were found in cache (automatically applied)
    pub cached_mappings: Vec<FieldMappingSuggestion>,
    /// New mappings suggested by AI (require user confirmation)
    pub suggested_mappings: Vec<FieldMappingSuggestion>,
    /// Fields that could not be confidently mapped (always includes a best-guess suggestion)
    pub uncertain_mappings: Vec<FieldMappingSuggestion>,
    /// Standard fields from taxonomy that are available for mapping
    pub available_target_fields: Vec<TaxonomyField>,
}

/// Represents a field in the ARDA taxonomy/schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyField {
    /// Field name in the standard schema
    pub name: String,
    /// Human-readable description
    pub description: String,
    /// Expected data type
    pub data_type: String,
    /// Whether this field is required
    pub required: bool,
    /// Example values to help users understand the field
    pub examples: Vec<String>,
}

/// User's decision on a mapping suggestion
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MappingDecision {
    /// The source CSV column name
    pub source_field: String,
    /// The target standard field (may differ from AI suggestion if user corrects it)
    pub target_field: String,
    /// Whether the user approved this mapping
    pub approved: bool,
    /// If rejected, the reason why (used for training data)
    pub rejection_reason: Option<String>,
    /// Original confidence score from AI
    pub confidence: f32,
}

/// Request body for applying confirmed mappings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingConfirmationRequest {
    /// Session ID from the preview response
    pub session_id: String,
    /// User's decisions on all mappings
    pub decisions: Vec<MappingDecision>,
}

/// A cached field mapping stored in SurrealDB
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedFieldMapping {
    /// SurrealDB record ID
    pub id: Option<Thing>,
    /// The source CSV column name (normalized for matching)
    pub source_field: String,
    /// The target standard field name
    pub target_field: String,
    /// Original confidence score when first suggested
    pub confidence_score: f32,
    /// Whether this mapping was approved by a user
    pub approved_by_user: bool,
    /// If rejected, the reason provided by the user
    pub rejection_reason: Option<String>,
    /// Sample values seen for this field (for validation)
    pub sample_values: Vec<String>,
    /// When this mapping was first created
    pub created_at: DateTime<Utc>,
    /// When this mapping was last used
    pub last_used_at: Option<DateTime<Utc>>,
    /// How many times this mapping has been used
    pub usage_count: i32,
}

/// Request to export training data for OpenPipe
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenPipeTrainingExample {
    /// Input: the field name and sample values
    pub input: OpenPipeInput,
    /// Output: the correct mapping
    pub output: OpenPipeOutput,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenPipeInput {
    /// The CSV column name
    pub csv_column: String,
    /// Sample values from this column
    pub sample_values: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenPipeOutput {
    /// The correct standard field name
    pub standard_field: String,
    /// Confidence level (1.0 for user-approved mappings)
    pub confidence: f32,
}

/// Response for the field mappings list endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMappingsListResponse {
    /// All cached mappings
    pub mappings: Vec<CachedFieldMapping>,
    /// Total count
    pub total: usize,
}

/// Query parameters for filtering field mappings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMappingsQuery {
    /// Filter by approval status
    pub approved_only: Option<bool>,
    /// Minimum confidence score
    pub min_confidence: Option<f32>,
    /// Minimum usage count
    pub min_usage: Option<i32>,
    /// Limit results
    pub limit: Option<i32>,
}
