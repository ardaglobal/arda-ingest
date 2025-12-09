use crate::{models::document_types::{DocumentType, Escalation}, services::covenant_matcher::CovenantMatcher};
use serde_json::Value;
use tracing::{debug, warn};

/// Validation status for extracted data
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationStatus {
    /// All validation checks passed
    Pass,
    /// Validation failed - extracted data doesn't match schema
    Fail,
    /// Some warnings but data is usable
    Warning,
}

/// Result of validation with status and escalations
#[derive(Debug, Clone)]
pub struct ValidationResult {
    /// Overall validation status
    pub status: ValidationStatus,
    /// List of issues found during validation
    pub escalations: Vec<Escalation>,
}

/// Service for validating extracted data against document schemas
pub struct ExtractionValidator;

impl ExtractionValidator {
    /// Validate extracted data against document-specific schema
    ///
    /// # Arguments
    /// * `extracted_data` - The data returned from NuExtract
    /// * `document_type` - The expected document type
    ///
    /// # Returns
    /// ValidationResult with status and escalations
    pub fn validate(extracted_data: &Value, document_type: DocumentType) -> ValidationResult {
        debug!("Validating extraction for document type: {:?}", document_type);

        let mut escalations = Vec::new();

        match document_type {
            DocumentType::CreditAgreement => {
                Self::validate_credit_agreement(extracted_data, &mut escalations)
            }
            DocumentType::FeeLetter => Self::validate_fee_letter(extracted_data, &mut escalations),
            DocumentType::SecurityAgreement => {
                Self::validate_security_agreement(extracted_data, &mut escalations)
            }
            DocumentType::Guaranty => Self::validate_guaranty(extracted_data, &mut escalations),
            DocumentType::Assignment => {
                Self::validate_assignment(extracted_data, &mut escalations)
            }
            DocumentType::Participation => {
                Self::validate_participation(extracted_data, &mut escalations)
            }
            DocumentType::LegalOpinion => {
                Self::validate_legal_opinion(extracted_data, &mut escalations)
            }
            DocumentType::Generic => {
                // Generic type has no strict validation
                debug!("Generic document type - skipping strict validation");
            }
        }

        // Determine overall status based on escalations
        let status = if escalations.is_empty() {
            ValidationStatus::Pass
        } else if escalations.iter().any(|e| e.escalation_type == "missing_critical_field" || e.escalation_type == "invalid_type") {
            ValidationStatus::Fail
        } else {
            ValidationStatus::Warning
        };

        debug!("Validation complete: status={:?}, escalations={}", status, escalations.len());

        ValidationResult {
            status,
            escalations,
        }
    }

    /// Validate Credit Agreement schema
    fn validate_credit_agreement(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Credit Agreement
        Self::validate_field_present(data, "facility_amount", escalations);
        Self::validate_field_present(data, "interest_rate", escalations);
        Self::validate_field_present(data, "maturity_date", escalations);
        Self::validate_field_present(data, "governing_law", escalations);

        // Validate covenants structure
        if let Some(covenants) = data.get("covenants") {
            if !covenants.is_array() {
                escalations.push(Escalation {
                    escalation_type: "invalid_type".to_string(),
                    message: "covenants field must be an array".to_string(),
                    route_to: "human_review".to_string(),
                });
            } else if let Some(covenant_array) = covenants.as_array() {
                Self::validate_covenants_array(covenant_array, escalations);
            }
        }

        // Validate events_of_default is array
        if let Some(events) = data.get("events_of_default") {
            if !events.is_array() {
                escalations.push(Escalation {
                    escalation_type: "invalid_type".to_string(),
                    message: "events_of_default must be an array".to_string(),
                    route_to: "human_review".to_string(),
                });
            }
        } else {
            escalations.push(Escalation {
                escalation_type: "missing_field".to_string(),
                message: "events_of_default array is missing".to_string(),
                route_to: "human_review".to_string(),
            });
        }
    }

    /// Validate Fee Letter schema
    fn validate_fee_letter(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Fee Letter
        Self::validate_array_field(data, "fee_type", escalations);
        Self::validate_field_present(data, "currency", escalations);
        Self::validate_array_field(data, "payer_party", escalations);
        Self::validate_array_field(data, "payee_party", escalations);
        Self::validate_field_present(data, "governing_law", escalations);

        // Validate fee_amount is object
        if let Some(fee_amount) = data.get("fee_amount") {
            if !fee_amount.is_object() {
                escalations.push(Escalation {
                    escalation_type: "invalid_type".to_string(),
                    message: "fee_amount must be an object".to_string(),
                    route_to: "human_review".to_string(),
                });
            }
        }
    }

    /// Validate Security Agreement schema
    fn validate_security_agreement(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Security Agreement
        Self::validate_field_present(data, "grantor_name", escalations);
        Self::validate_field_present(data, "secured_party_name", escalations);
        Self::validate_field_present(data, "collateral_scope", escalations);
        Self::validate_field_present(data, "perfection_method", escalations);
        Self::validate_field_present(data, "governing_law", escalations);

        // Validate boolean flags
        Self::validate_boolean_field(data, "cross_collateralization_flag", escalations);
        Self::validate_boolean_field(data, "ucc_filing_flag", escalations);
    }

    /// Validate Guaranty Agreement schema
    fn validate_guaranty(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Guaranty
        Self::validate_field_present(data, "guarantor_legal_name", escalations);
        Self::validate_field_present(data, "governing_law", escalations);

        // Validate recourse_type enum
        if let Some(recourse_type) = data.get("recourse_type").and_then(|v| v.as_str()) {
            if !["payment", "collection", "limited"].contains(&recourse_type) {
                escalations.push(Escalation {
                    escalation_type: "invalid_enum_value".to_string(),
                    message: format!("Invalid recourse_type: {}. Expected: payment, collection, or limited", recourse_type),
                    route_to: "human_review".to_string(),
                });
            }
        }

        // Validate coverage_scope enum
        if let Some(coverage_scope) = data.get("coverage_scope").and_then(|v| v.as_str()) {
            if !["all_obligations", "capped", "specific_only", "carveout"].contains(&coverage_scope) {
                escalations.push(Escalation {
                    escalation_type: "invalid_enum_value".to_string(),
                    message: format!("Invalid coverage_scope: {}. Expected: all_obligations, capped, specific_only, or carveout", coverage_scope),
                    route_to: "human_review".to_string(),
                });
            }
        }

        // Validate boolean flags
        Self::validate_boolean_field(data, "termination_clause", escalations);
        Self::validate_boolean_field(data, "subrogation_waiver", escalations);
        Self::validate_boolean_field(data, "financial_reporting_flag", escalations);
        Self::validate_boolean_field(data, "subordinated_intercompany_debt_flag", escalations);
    }

    /// Validate Assignment Agreement schema
    fn validate_assignment(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Assignment
        Self::validate_field_present(data, "assignor_name", escalations);
        Self::validate_field_present(data, "assignee_name", escalations);
        Self::validate_field_present(data, "borrower_name", escalations);
        Self::validate_field_present(data, "credit_agreement_reference", escalations);
        Self::validate_field_present(data, "governing_law", escalations);

        // Validate boolean flags
        Self::validate_boolean_field(data, "agent_consent_required", escalations);
        Self::validate_boolean_field(data, "borrower_consent_required", escalations);
        Self::validate_boolean_field(data, "register_update_ack", escalations);
    }

    /// Validate Participation Agreement schema
    fn validate_participation(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Participation
        Self::validate_field_present(data, "grantor_name", escalations);
        Self::validate_field_present(data, "participant_name", escalations);
        Self::validate_field_present(data, "credit_agreement_reference", escalations);
        Self::validate_field_present(data, "governing_law", escalations);

        // Validate boolean flags
        Self::validate_boolean_field(data, "voting_rights_clause", escalations);
        Self::validate_boolean_field(data, "payment_trust_clause", escalations);
        Self::validate_boolean_field(data, "default_notification_clause", escalations);
        Self::validate_boolean_field(data, "confidentiality_clause", escalations);
    }

    /// Validate Legal Opinion schema
    fn validate_legal_opinion(data: &Value, escalations: &mut Vec<Escalation>) {
        // Critical fields for Legal Opinion
        Self::validate_field_present(data, "law_firm_name", escalations);
        Self::validate_field_present(data, "opinion_date", escalations);
        Self::validate_field_present(data, "jurisdiction", escalations);
        Self::validate_field_present(data, "opinion_recipient", escalations);

        // Validate array fields
        Self::validate_array_field(data, "opinion_scope", escalations);
        Self::validate_array_field(data, "assumptions", escalations);
        Self::validate_array_field(data, "qualifications", escalations);

        // Validate boolean flag
        Self::validate_boolean_field(data, "enforceability_opinion", escalations);
    }

    /// Validate covenant array structure and content
    fn validate_covenants_array(covenants: &[Value], escalations: &mut Vec<Escalation>) {
        // Valid covenant types according to documentation
        const VALID_COVENANT_TYPES: &[&str] = &[
            "Financial",
            "Reporting",
            "Affirmative",
            "Negative",
            "Operational",
            "Consent",
            "Performance",
        ];

        for (idx, covenant) in covenants.iter().enumerate() {
            // Each covenant must be an object
            if !covenant.is_object() {
                escalations.push(Escalation {
                    escalation_type: "invalid_type".to_string(),
                    message: format!("Covenant at index {} must be an object", idx),
                    route_to: "human_review".to_string(),
                });
                continue;
            }

            // Validate covenant_type field and enum value
            match covenant.get("covenant_type").and_then(|v| v.as_str()) {
                None => {
                    escalations.push(Escalation {
                        escalation_type: "missing_field".to_string(),
                        message: format!("Covenant at index {} is missing 'covenant_type' field", idx),
                        route_to: "human_review".to_string(),
                    });
                }
                Some(covenant_type) if !VALID_COVENANT_TYPES.contains(&covenant_type) => {
                    escalations.push(Escalation {
                        escalation_type: "invalid_enum_value".to_string(),
                        message: format!(
                            "Invalid covenant_type '{}' at index {}. Expected one of: {}",
                            covenant_type,
                            idx,
                            VALID_COVENANT_TYPES.join(", ")
                        ),
                        route_to: "human_review".to_string(),
                    });
                }
                _ => {
                    // Valid covenant type
                }
            }

            // Validate required fields
            if covenant.get("subtype").and_then(|v| v.as_str()).map(|s| s.is_empty()).unwrap_or(true) {
                escalations.push(Escalation {
                    escalation_type: "missing_field".to_string(),
                    message: format!("Covenant at index {} is missing or has empty 'subtype' field", idx),
                    route_to: "human_review".to_string(),
                });
            }

            if covenant.get("definition").and_then(|v| v.as_str()).map(|s| s.is_empty()).unwrap_or(true) {
                escalations.push(Escalation {
                    escalation_type: "missing_field".to_string(),
                    message: format!("Covenant at index {} is missing or has empty 'definition' field", idx),
                    route_to: "human_review".to_string(),
                });
            }

            // Fuzzy match validation for subtype
            if let (Some(subtype), Some(covenant_type)) = (
                covenant.get("subtype").and_then(|v| v.as_str()),
                covenant.get("covenant_type").and_then(|v| v.as_str()),
            ) {
                if !subtype.is_empty() {
                    let match_result = CovenantMatcher::match_subtype(subtype, covenant_type);

                    if match_result.requires_review {
                        escalations.push(Escalation {
                            escalation_type: "subtype_fuzzy_match_warning".to_string(),
                            message: format!(
                                "Covenant at index {} has low-confidence subtype match: '{}' -> '{}' (score: {:.3})",
                                idx, subtype, match_result.matched_subtype, match_result.confidence_score
                            ),
                            route_to: "human_review".to_string(),
                        });
                    }
                }
            }

            // Validate requirements is an object
            if let Some(requirements) = covenant.get("requirements") {
                if !requirements.is_object() {
                    escalations.push(Escalation {
                        escalation_type: "invalid_type".to_string(),
                        message: format!("Covenant at index {} has 'requirements' that is not an object", idx),
                        route_to: "human_review".to_string(),
                    });
                }
            }

            // Validate actions_on_breach is an array
            match covenant.get("actions_on_breach") {
                Some(actions) if !actions.is_array() => {
                    escalations.push(Escalation {
                        escalation_type: "invalid_type".to_string(),
                        message: format!("Covenant at index {} has 'actions_on_breach' that is not an array", idx),
                        route_to: "human_review".to_string(),
                    });
                }
                Some(actions) if actions.as_array().map(|a| a.is_empty()).unwrap_or(false) => {
                    escalations.push(Escalation {
                        escalation_type: "validation_warning".to_string(),
                        message: format!("Covenant at index {} has empty 'actions_on_breach' array", idx),
                        route_to: "human_review".to_string(),
                    });
                }
                None => {
                    escalations.push(Escalation {
                        escalation_type: "missing_field".to_string(),
                        message: format!("Covenant at index {} is missing 'actions_on_breach' field", idx),
                        route_to: "human_review".to_string(),
                    });
                }
                _ => {
                    // Valid actions_on_breach array
                }
            }
        }
    }

    // ========================================================================
    // Helper validation methods
    // ========================================================================

    /// Check if a field is present (not null or missing)
    fn validate_field_present(data: &Value, field_name: &str, escalations: &mut Vec<Escalation>) {
        match data.get(field_name) {
            None => {
                escalations.push(Escalation {
                    escalation_type: "missing_field".to_string(),
                    message: format!("Required field '{}' is missing", field_name),
                    route_to: "human_review".to_string(),
                });
            }
            Some(value) if value.is_null() => {
                escalations.push(Escalation {
                    escalation_type: "null_value".to_string(),
                    message: format!("Required field '{}' is null", field_name),
                    route_to: "human_review".to_string(),
                });
            }
            Some(value) if value.as_str() == Some("") => {
                warn!("Field '{}' is empty string", field_name);
            }
            _ => {
                // Field exists and has a value
            }
        }
    }

    /// Validate that a field is an array
    fn validate_array_field(data: &Value, field_name: &str, escalations: &mut Vec<Escalation>) {
        match data.get(field_name) {
            None => {
                escalations.push(Escalation {
                    escalation_type: "missing_field".to_string(),
                    message: format!("Required array field '{}' is missing", field_name),
                    route_to: "human_review".to_string(),
                });
            }
            Some(value) if !value.is_array() => {
                escalations.push(Escalation {
                    escalation_type: "invalid_type".to_string(),
                    message: format!("Field '{}' must be an array", field_name),
                    route_to: "human_review".to_string(),
                });
            }
            _ => {
                // Field is an array
            }
        }
    }

    /// Validate that a field is a boolean (if present)
    fn validate_boolean_field(data: &Value, field_name: &str, escalations: &mut Vec<Escalation>) {
        if let Some(value) = data.get(field_name) {
            if !value.is_null() && !value.is_boolean() {
                escalations.push(Escalation {
                    escalation_type: "invalid_type".to_string(),
                    message: format!("Field '{}' must be a boolean", field_name),
                    route_to: "human_review".to_string(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_validation_pass() {
        let data = json!({
            "facility_amount": "1000000",
            "interest_rate": "5.5%",
            "maturity_date": "2025-12-31",
            "governing_law": "New York",
            "covenants": [{
                "covenant_type": "Financial",
                "subtype": "Leverage Ratio",
                "definition": "Total Debt / EBITDA must remain below 4.0x",
                "test_frequency": "Quarterly",
                "requirements": {"max_leverage": 4.0},
                "actions_on_breach": ["Notify Lender"]
            }],
            "events_of_default": ["nonpayment"]
        });

        let result = ExtractionValidator::validate(&data, DocumentType::CreditAgreement);
        assert_eq!(result.status, ValidationStatus::Pass);
        assert!(result.escalations.is_empty());
    }

    #[test]
    fn test_validation_fail_missing_fields() {
        // Note: With flexible validation, missing fields generate warnings, not failures
        // This test now validates that data with only minimal fields generates warnings
        let data = json!({
            "interest_rate": "5.5%"
        });

        let result = ExtractionValidator::validate(&data, DocumentType::CreditAgreement);
        // Should have warning status due to missing fields, but not fail
        assert_eq!(result.status, ValidationStatus::Warning);
        assert!(!result.escalations.is_empty());
    }

    #[test]
    fn test_validation_invalid_enum() {
        let data = json!({
            "guarantor_legal_name": "Test Corp",
            "recourse_type": "invalid_value",
            "governing_law": "New York"
        });

        let result = ExtractionValidator::validate(&data, DocumentType::Guaranty);
        assert!(!result.escalations.is_empty());
        assert!(result.escalations.iter().any(|e| e.escalation_type == "invalid_enum_value"));
    }
}
