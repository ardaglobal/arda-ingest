use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Helper function to deserialize null strings as empty strings
fn deserialize_null_default<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

/// Custom deserializer for covenant_type that handles case-insensitive matching
/// The alias="type" attribute handles the field name mapping, this handles case-insensitive values
fn deserialize_covenant_type<'de, D>(deserializer: D) -> Result<CovenantType, D::Error>
where
    D: Deserializer<'de>,
{
    // Deserialize as a string first
    let type_str: String = String::deserialize(deserializer)?;

    // Case-insensitive matching
    match type_str.to_lowercase().as_str() {
        "financial" => Ok(CovenantType::Financial),
        "reporting" => Ok(CovenantType::Reporting),
        "affirmative" => Ok(CovenantType::Affirmative),
        "negative" => Ok(CovenantType::Negative),
        "operational" => Ok(CovenantType::Operational),
        "consent" => Ok(CovenantType::Consent),
        "performance" => Ok(CovenantType::Performance),
        "other" | "" => Ok(CovenantType::Other), // Default to Other for unknown types or empty
        _ => Ok(CovenantType::Other),            // Default to Other for unknown types
    }
}

/// Covenant type enumeration covering all 6 main categories plus Performance
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "PascalCase")]
pub enum CovenantType {
    /// Financial covenants: ratios, thresholds, performance levels
    Financial,
    /// Reporting covenants: financial statements, compliance certificates
    Reporting,
    /// Affirmative covenants: actions borrower must take
    Affirmative,
    /// Negative covenants: restrictions on borrower actions
    Negative,
    /// Operational & collateral covenants: collateral quality and management
    Operational,
    /// Information & consent covenants: approval requirements
    Consent,
    /// Performance covenants: asset or portfolio-based metrics
    Performance,
    /// Catch-all for any other covenant types from extraction
    /// Also used as default when covenant_type is missing
    #[serde(other)]
    #[default]
    Other,
}

/// Represents a single covenant extracted from a credit agreement
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Covenant {
    /// The type of covenant (Financial, Reporting, etc.)
    /// Defaults to Other if missing from extraction
    /// Supports both "covenant_type" and "type" field names from extraction
    /// Handles case-insensitive matching (e.g., "other" -> Other)
    #[serde(
        default,
        alias = "type",
        deserialize_with = "deserialize_covenant_type"
    )]
    pub covenant_type: CovenantType,

    /// Specific subtype within the covenant category
    /// Examples: "Leverage Ratio", "Compliance Certificate", "Restricted Payments"
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub subtype: String,

    /// Definition or description of the covenant
    /// Supports both "definition" and "details" field names from extraction
    #[serde(
        default,
        deserialize_with = "deserialize_null_default",
        alias = "details"
    )]
    pub definition: String,

    /// Testing frequency for the covenant
    /// Examples: "Quarterly", "Daily", "Continuous", "Event Driven"
    pub test_frequency: Option<String>,

    /// Type-specific requirements as a flexible JSON object
    /// Structure varies by covenant type
    #[serde(default)]
    pub requirements: Option<Value>,

    /// Actions triggered when covenant is breached
    /// Examples: ["Notify Lender", "Trigger Default Waterfall"]
    #[serde(default)]
    pub actions_on_breach: Vec<String>,

    /// Reference to the section in the credit agreement
    /// Examples: "Section 7.11", "Article VI"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_reference: Option<String>,
}

// ============================================================================
// QUERY & RESPONSE TYPES
// ============================================================================

/// Query parameters for filtering covenants
#[derive(Debug, Clone, Serialize, Deserialize, Default, utoipa::IntoParams)]
pub struct CovenantQuery {
    /// Filter by source document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,

    /// Filter by covenant type (case-insensitive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub covenant_type: Option<String>,

    /// Filter by covenant subtype (case-insensitive exact match)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtype: Option<String>,

    /// Filter by test frequency (case-insensitive exact match)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_frequency: Option<String>,

    /// Full-text search query (searches definition, subtype, and requirements)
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    // Test-only helper implementations
    impl CovenantType {
        /// Convert CovenantType to a string representation
        pub fn as_str(&self) -> &str {
            match self {
                CovenantType::Financial => "Financial",
                CovenantType::Reporting => "Reporting",
                CovenantType::Affirmative => "Affirmative",
                CovenantType::Negative => "Negative",
                CovenantType::Operational => "Operational",
                CovenantType::Consent => "Consent",
                CovenantType::Performance => "Performance",
                CovenantType::Other => "Other",
            }
        }
    }

    impl Covenant {
        /// Create a new covenant with basic fields
        pub fn new(covenant_type: CovenantType, subtype: String, definition: String) -> Self {
            Self {
                covenant_type,
                subtype,
                definition,
                test_frequency: None,
                requirements: Some(Value::Object(serde_json::Map::new())),
                actions_on_breach: Vec::new(),
                section_reference: None,
            }
        }

        /// Check if the covenant is valid
        /// A covenant is considered valid if it has at least one action on breach
        pub fn is_valid(&self) -> bool {
            !self.actions_on_breach.is_empty()
        }
    }

    /// Collection of covenants with helper methods for analysis
    #[derive(Debug, Clone, Default, Serialize, Deserialize)]
    pub struct CovenantCollection {
        covenants: Vec<Covenant>,
    }

    impl CovenantCollection {
        /// Create a new empty covenant collection
        pub fn new() -> Self {
            Self {
                covenants: Vec::new(),
            }
        }

        /// Add a covenant to the collection
        pub fn add_covenant(&mut self, covenant: Covenant) {
            self.covenants.push(covenant);
        }

        /// Get the total number of covenants
        pub fn count(&self) -> usize {
            self.covenants.len()
        }

        /// Get all covenants of a specific type
        pub fn covenants_by_type(&self, covenant_type: &CovenantType) -> Vec<&Covenant> {
            self.covenants
                .iter()
                .filter(|c| &c.covenant_type == covenant_type)
                .collect()
        }

        /// Get counts of covenants by type
        pub fn counts_by_type(&self) -> HashMap<String, usize> {
            let mut counts = HashMap::new();
            for covenant in &self.covenants {
                let type_str = covenant.covenant_type.as_str().to_string();
                *counts.entry(type_str).or_insert(0) += 1;
            }
            counts
        }
    }

    #[test]
    fn test_covenant_creation() {
        let covenant = Covenant::new(
            CovenantType::Financial,
            "Leverage Ratio".to_string(),
            "Total Debt / EBITDA must remain below 4.0x".to_string(),
        );

        assert_eq!(covenant.covenant_type, CovenantType::Financial);
        assert_eq!(covenant.subtype, "Leverage Ratio");
        assert!(!covenant.is_valid()); // Not valid yet - no actions_on_breach
    }

    #[test]
    fn test_covenant_validation() {
        let mut covenant = Covenant::new(
            CovenantType::Reporting,
            "Compliance Certificate".to_string(),
            "Borrower must deliver compliance certificate quarterly".to_string(),
        );

        covenant.actions_on_breach = vec!["Notify Agent".to_string()];
        assert!(covenant.is_valid());
    }

    #[test]
    fn test_covenant_collection() {
        let mut collection = CovenantCollection::new();

        let covenant1 = Covenant {
            covenant_type: CovenantType::Financial,
            subtype: "Leverage Ratio".to_string(),
            definition: "Test definition".to_string(),
            test_frequency: Some("Quarterly".to_string()),
            requirements: Some(json!({"max_leverage": 4.0})),
            actions_on_breach: vec!["Notify Lender".to_string()],
            section_reference: None,
        };

        let covenant2 = Covenant {
            covenant_type: CovenantType::Negative,
            subtype: "Restricted Payments".to_string(),
            definition: "No dividends without consent".to_string(),
            test_frequency: Some("Continuous".to_string()),
            requirements: Some(json!({"minimum_fccr": 1.2})),
            actions_on_breach: vec!["Block Payment".to_string()],
            section_reference: None,
        };

        collection.add_covenant(covenant1);
        collection.add_covenant(covenant2);

        assert_eq!(collection.count(), 2);

        let financial_covenants = collection.covenants_by_type(&CovenantType::Financial);
        assert_eq!(financial_covenants.len(), 1);

        let counts = collection.counts_by_type();
        assert_eq!(counts.get("Financial"), Some(&1));
        assert_eq!(counts.get("Negative"), Some(&1));
    }

    #[test]
    fn test_covenant_serialization() {
        let covenant = Covenant {
            covenant_type: CovenantType::Financial,
            subtype: "Leverage Ratio".to_string(),
            definition: "Total Debt / EBITDA must remain below 4.0x".to_string(),
            test_frequency: Some("Quarterly".to_string()),
            requirements: Some(json!({
                "max_leverage": 4.0,
                "calculation_method": "total_debt / ebitda"
            })),
            actions_on_breach: vec![
                "Notify Lender".to_string(),
                "Trigger Default Waterfall".to_string(),
            ],
            section_reference: Some("Section 7.11".to_string()),
        };

        let json = serde_json::to_string(&covenant).unwrap();
        let deserialized: Covenant = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.covenant_type, covenant.covenant_type);
        assert_eq!(deserialized.subtype, covenant.subtype);
        assert_eq!(deserialized.actions_on_breach.len(), 2);
    }
}
