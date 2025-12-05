use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Covenant type enumeration covering all 6 main categories plus Performance
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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
}

/// Represents a single covenant extracted from a credit agreement
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Covenant {
    /// The type of covenant (Financial, Reporting, etc.)
    pub covenant_type: CovenantType,

    /// Specific subtype within the covenant category
    /// Examples: "Leverage Ratio", "Compliance Certificate", "Restricted Payments"
    pub subtype: String,

    /// Definition or description of the covenant
    pub definition: String,

    /// Testing frequency for the covenant
    /// Examples: "Quarterly", "Daily", "Continuous", "Event Driven"
    pub test_frequency: Option<String>,

    /// Type-specific requirements as a flexible JSON object
    /// Structure varies by covenant type
    pub requirements: Value,

    /// Actions triggered when covenant is breached
    /// Examples: ["Notify Lender", "Trigger Default Waterfall"]
    pub actions_on_breach: Vec<String>,

    /// Reference to the section in the credit agreement
    /// Examples: "Section 7.11", "Article VI"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_reference: Option<String>,
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
            requirements: json!({"max_leverage": 4.0}),
            actions_on_breach: vec!["Notify Lender".to_string()],
            section_reference: None,
        };

        let covenant2 = Covenant {
            covenant_type: CovenantType::Negative,
            subtype: "Restricted Payments".to_string(),
            definition: "No dividends without consent".to_string(),
            test_frequency: Some("Continuous".to_string()),
            requirements: json!({"minimum_fccr": 1.2}),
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
            requirements: json!({
                "max_leverage": 4.0,
                "calculation_method": "total_debt / ebitda"
            }),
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
