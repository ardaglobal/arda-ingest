use serde::{Deserialize, Serialize};

/// Complete credit agreement package extracted from Credit Agreements
///
/// This structure matches the user-provided JSON schema exactly.
/// Credit agreements are stored separately from covenants (which have their own detailed table).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditAgreementPackage {
    /// Document classification
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc_type: Option<String>,

    /// Core credit agreement data
    pub credit_agreement: CreditAgreementDetails,

    /// Related documents referenced in the credit agreement
    #[serde(default)]
    pub linked_documents: Vec<String>,

    /// Processing escalations for manual review
    #[serde(default)]
    pub escalations: Vec<Escalation>,
}

/// Core credit agreement details
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditAgreementDetails {
    /// Borrower legal name (optional - some agreements may not have a borrower)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower: Option<String>,

    /// Lender legal name (e.g., administrative agent, facility agent)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lender: Option<String>,

    /// Originator legal name (e.g., lead arranger, bookrunner)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub originator: Option<String>,

    /// Investor legal name (may be same as originator)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor: Option<String>,

    /// Facility amount in base currency units (e.g., 1000000.0 for $1M)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facility_amount: Option<f64>,

    /// Interest rate description (e.g., "SOFR + 250 bps")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interest_rate: Option<String>,

    /// Maturity date in ISO 8601 format (YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maturity_date: Option<String>,

    /// High-level covenant summary (detailed covenants stored separately in covenants table)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub covenants: Option<CovenantsSummary>,

    /// List of events of default
    #[serde(default)]
    pub events_of_default: Vec<String>,

    /// Governing law jurisdiction (e.g., "New York", "Delaware")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub governing_law: Option<String>,

    /// How amendments can be made to the agreement
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amendment_mechanics: Option<String>,
}

/// High-level covenant summary
///
/// Note: This is a summary only. Detailed covenant information with full requirements,
/// test frequencies, and actions on breach is stored separately in the `covenants` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CovenantsSummary {
    /// Leverage ratio covenant (e.g., "Total Debt / EBITDA <= 3.5x")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leverage_ratio: Option<String>,

    /// Interest coverage covenant (e.g., "EBITDA / Interest Expense >= 2.0x")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interest_coverage: Option<String>,
}

/// Escalation for manual review
///
/// When extraction detects anomalies or high-risk terms, escalations are created
/// for human review and routing to appropriate team members.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Escalation {
    /// Type of escalation (e.g., "covenant_tightness", "unusual_term")
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub r#type: Option<String>,

    /// Human-readable message describing the issue
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,

    /// Team or person to route this escalation to (e.g., "Credit Risk", "Legal")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route_to: Option<String>,
}

impl Default for CreditAgreementPackage {
    fn default() -> Self {
        Self {
            doc_type: None,
            credit_agreement: CreditAgreementDetails::default(),
            linked_documents: Vec::new(),
            escalations: Vec::new(),
        }
    }
}

impl Default for CreditAgreementDetails {
    fn default() -> Self {
        Self {
            borrower: None,
            lender: None,
            originator: None,
            investor: None,
            facility_amount: None,
            interest_rate: None,
            maturity_date: None,
            covenants: None,
            events_of_default: Vec::new(),
            governing_law: None,
            amendment_mechanics: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_credit_agreement_serialization() {
        let package = CreditAgreementPackage {
            doc_type: Some("CreditAgreement".to_string()),
            credit_agreement: CreditAgreementDetails {
                borrower: Some("Test Borrower Inc.".to_string()),
                lender: Some("Test Bank".to_string()),
                originator: Some("Test Originator".to_string()),
                investor: Some("Test Investor".to_string()),
                facility_amount: Some(1000000.0),
                interest_rate: Some("SOFR + 250 bps".to_string()),
                maturity_date: Some("2028-12-31".to_string()),
                covenants: Some(CovenantsSummary {
                    leverage_ratio: Some("Total Debt / EBITDA <= 3.5x".to_string()),
                    interest_coverage: Some("EBITDA / Interest Expense >= 2.0x".to_string()),
                }),
                events_of_default: vec!["Payment default".to_string()],
                governing_law: Some("New York".to_string()),
                amendment_mechanics: Some("Majority lender consent".to_string()),
            },
            linked_documents: vec!["Fee Letter".to_string()],
            escalations: vec![Escalation {
                r#type: Some("covenant_tightness".to_string()),
                message: Some("Leverage ratio > 3.0x exceeds policy".to_string()),
                route_to: Some("Credit Risk".to_string()),
            }],
        };

        // Test serialization
        let json = serde_json::to_string(&package).unwrap();
        assert!(json.contains("facility_amount"));
        assert!(json.contains("1000000"));

        // Test deserialization
        let deserialized: CreditAgreementPackage = serde_json::from_str(&json).unwrap();
        assert_eq!(
            deserialized.credit_agreement.facility_amount,
            Some(1000000.0)
        );
        assert_eq!(
            deserialized.credit_agreement.interest_rate,
            Some("SOFR + 250 bps".to_string())
        );
    }

    #[test]
    fn test_credit_agreement_default() {
        let package = CreditAgreementPackage::default();
        assert!(package.doc_type.is_none());
        assert!(package.credit_agreement.facility_amount.is_none());
        assert_eq!(package.linked_documents.len(), 0);
        assert_eq!(package.escalations.len(), 0);
    }

    #[test]
    fn test_partial_deserialization() {
        let json = r#"{
            "credit_agreement": {
                "facility_amount": 5000000.0,
                "interest_rate": "Prime + 3.0%"
            }
        }"#;

        let package: CreditAgreementPackage = serde_json::from_str(json).unwrap();
        assert_eq!(package.credit_agreement.facility_amount, Some(5000000.0));
        assert_eq!(
            package.credit_agreement.interest_rate,
            Some("Prime + 3.0%".to_string())
        );
        assert!(package.credit_agreement.governing_law.is_none());
    }
}
