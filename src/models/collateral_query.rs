use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Query parameters for filtering collaterals
#[derive(Debug, Clone, Serialize, Deserialize, Default, utoipa::IntoParams)]
pub struct CollateralQuery {
    /// Filter by source document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,

    /// Filter by grantor name (fuzzy match against normalized_grantor)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grantor_name: Option<String>,

    /// Filter by secured party name (fuzzy match against normalized_secured_party)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secured_party_name: Option<String>,

    /// Filter by presence of pledged securities
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_pledged_securities: Option<bool>,

    /// Filter by presence of Article 9 collateral
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_article_9: Option<bool>,

    /// Filter by presence of real property collateral
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_real_property: Option<bool>,

    /// Full-text search query (searches collateral_package JSON)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,

    /// Maximum number of collaterals to return
    #[serde(default = "default_collateral_limit")]
    pub limit: usize,

    /// Number of collaterals to skip for pagination
    #[serde(default)]
    pub offset: usize,
}

fn default_collateral_limit() -> usize {
    50
}

/// Response containing filtered collaterals with pagination metadata
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CollateralQueryResponse {
    /// Array of collateral packages
    pub collaterals: Vec<Value>,

    /// Total count of collaterals matching filters (before pagination)
    pub total: usize,

    /// Number of collaterals in this response
    pub count: usize,

    /// Limit used for pagination
    pub limit: usize,

    /// Offset used for pagination
    pub offset: usize,
}
