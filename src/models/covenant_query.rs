use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Query parameters for filtering covenants
#[derive(Debug, Clone, Serialize, Deserialize, Default, utoipa::IntoParams)]
pub struct CovenantQuery {
    /// Filter by source document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,

    /// Filter by covenant type (case-insensitive)
    /// Valid values: Financial, Reporting, Affirmative, Negative, Operational, Consent, Performance
    #[serde(skip_serializing_if = "Option::is_none")]
    pub covenant_type: Option<String>,

    /// Filter by covenant subtype (case-insensitive exact match)
    /// Examples: "Leverage Ratio", "Compliance Certificate"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtype: Option<String>,

    /// Filter by test frequency (case-insensitive exact match)
    /// Examples: "Quarterly", "Daily", "Continuous"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_frequency: Option<String>,

    /// Full-text search query (searches definition, subtype, and requirements)
    /// Uses case-insensitive substring matching
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,

    /// Maximum number of covenants to return
    #[serde(default = "default_covenant_limit")]
    pub limit: usize,

    /// Number of covenants to skip for pagination
    #[serde(default)]
    pub offset: usize,
}

fn default_covenant_limit() -> usize {
    50
}

/// Response containing filtered covenants with pagination metadata
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CovenantQueryResponse {
    /// Array of covenants with document context
    /// Each covenant includes: covenant_type, subtype, definition, test_frequency,
    /// requirements, actions_on_breach, section_reference, source_document_id, source_record_id
    pub covenants: Vec<Value>,

    /// Total count of covenants matching filters (before pagination)
    pub total: usize,

    /// Number of covenants in this response
    pub count: usize,

    /// Limit used for pagination
    pub limit: usize,

    /// Offset used for pagination
    pub offset: usize,
}
