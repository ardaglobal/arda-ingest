use serde::{Deserialize, Serialize};

/// Individual collateral item extracted for double pledge detection
///
/// This model represents a single collateral asset/item that can be used for
/// fuzzy matching, semantic similarity, and exact name matching in the double
/// pledge detection system.
///
/// # Examples
///
/// Pledged equity:
/// - name: "Banana Corp Equity"
/// - description: "50% pledged equity of Banana Corp"
/// - r#type: "pledged_equity"
/// - address: None
///
/// Real property:
/// - name: "Commercial Building"
/// - description: "123 Main St, Anytown, USA - owned real property"
/// - r#type: "real_property"
/// - address: Some("123 Main St, Anytown, USA")
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralItem {
    /// Unique identifier for the collateral item
    pub id: String,

    /// Source document ID
    pub document_id: String,

    /// Owner/user ID
    pub user_id: String,

    /// Grantor name (normalized)
    pub grantor_name: String,

    /// Secured party name (normalized)
    pub secured_party_name: String,

    /// Collateral item name (required - used for fuzzy matching)
    pub name: String,

    /// Address (optional - applies to physical assets, websites, wallet addresses)
    pub address: Option<String>,

    /// Type of collateral (e.g., "pledged_equity", "pledged_debt", "accounts", "inventory", etc.)
    pub r#type: String,

    /// Description of the collateral item
    pub description: String,

    /// Additional metadata as JSON (optional)
    pub metadata: Option<serde_json::Value>,

    /// Creation timestamp
    pub created_at: String,

    /// Last update timestamp
    pub updated_at: String,
}

/// Query parameters for filtering collateral items
#[derive(Debug, Clone, Serialize, Deserialize, Default, utoipa::IntoParams)]
pub struct CollateralItemQuery {
    /// Filter by source document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,

    /// Filter by grantor name (fuzzy match)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grantor_name: Option<String>,

    /// Filter by secured party name (fuzzy match)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secured_party_name: Option<String>,

    /// Filter by collateral type
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,

    /// Full-text search query (searches name and description)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,

    /// Maximum number of items to return
    #[serde(default = "default_collateral_item_limit")]
    pub limit: usize,

    /// Number of items to skip for pagination
    #[serde(default)]
    pub offset: usize,
}

fn default_collateral_item_limit() -> usize {
    100
}

/// Response containing filtered collateral items with pagination metadata
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CollateralItemQueryResponse {
    /// Array of collateral items
    pub items: Vec<CollateralItem>,

    /// Total count of items matching filters (before pagination)
    pub total: usize,

    /// Number of items in this response
    pub count: usize,

    /// Limit used for pagination
    pub limit: usize,

    /// Offset used for pagination
    pub offset: usize,
}

impl CollateralItem {
    /// Create a new collateral item
    pub fn new(
        document_id: String,
        user_id: String,
        grantor_name: String,
        secured_party_name: String,
        name: String,
        r#type: String,
        description: String,
    ) -> Self {
        let now = chrono::Utc::now().to_rfc3339();
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            document_id,
            user_id,
            grantor_name,
            secured_party_name,
            name,
            address: None,
            r#type,
            description,
            metadata: None,
            created_at: now.clone(),
            updated_at: now,
        }
    }

    /// Set the address for this collateral item
    pub fn with_address(mut self, address: String) -> Self {
        self.address = Some(address);
        self
    }

    /// Set metadata for this collateral item
    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Convert this collateral item to a CreateCollateralApiRequest for the credit server
    pub fn to_api_request(&self) -> crate::models::taxonomy::CreateCollateralApiRequest {
        use crate::models::taxonomy::CreateCollateralApiRequest;

        // Build metadata that includes all the collateral item information
        let mut metadata = serde_json::json!({
            "document_id": self.document_id,
            "user_id": self.user_id,
            "grantor_name": self.grantor_name,
            "secured_party_name": self.secured_party_name,
            "collateral_item_id": self.id,
            "collateral_item_type": self.r#type,
        });

        // Merge in existing metadata if present
        if let Some(existing_metadata) = &self.metadata {
            if let (Some(metadata_obj), Some(existing_obj)) =
                (metadata.as_object_mut(), existing_metadata.as_object())
            {
                for (key, value) in existing_obj {
                    metadata_obj.insert(key.clone(), value.clone());
                }
            }
        }

        CreateCollateralApiRequest {
            name: self.name.clone(),
            address: self.address.clone(),
            collateral_type: Some(self.r#type.clone()),
            custom_id: Some(self.id.clone()),
            description: Some(self.description.clone()),
            metadata: Some(metadata),
        }
    }
}
