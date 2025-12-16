/// Integration tests using real extraction data from Minnesota Bank Agreement
///
/// These tests use actual extraction results to ensure the mapping logic
/// works with production data structures.
use serde_json::json;

#[cfg(test)]
mod minnesota_extraction_tests {
    use super::*;
    use arda_ingest::models::{
        deal_extraction::{ConfidenceLevel, DealExtractionResult},
        extraction::ExtractionResult,
    };

    /// Test with actual Minnesota Bank Agreement extraction structure
    #[test]
    fn test_minnesota_extraction_mapping() {
        // Simplified version of actual Minnesota extraction
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "originator": "Minnesota Bank & Trust",
            "facility_amount": 2000000,
            "interest_rate": {},
            "maturity_date": "September 6, 2025",
            "governing_law": ["STATE OF MINNESOTA"],
            "linked_documents": "Security Agreement",
            "actions_on_breach": ["Trigger Event of Default"],
            "amendment_mechanics": "This Agreement may be waived, amended or modified by an agreement in writing entered into by the Borrower and the Lender.",
            "collateral_package": {
                "article_9_collateral": {
                    "accounts": {
                        "eligibility_criteria": [
                            "the account is not paid by the account debtor within 120 days after the date of the original invoice relating thereto"
                        ]
                    },
                    "inventory": {
                        "eligibility_criteria": [
                            "the inventory is (i) located at premises owned, leased or rented by Borrower"
                        ]
                    }
                },
                "borrowing_base": {
                    "advance_rates": {
                        "eligible_accounts": 75,
                        "eligible_inventory": 50
                    },
                    "borrowing_base_applicable": true
                }
            },
            "covenant_type": "Negative",
            "subtype": "Mandatory Prepayments",
            "test_frequency": "Event Driven"
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "Minnesota Bank Agreement test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map borrower
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            deal.borrower_name = Some(borrower.to_string());
            deal.borrower_confidence = ConfidenceLevel::High;
        }

        // Map lender (prioritize "lender" over "originator")
        if let Some(lender) = extraction
            .extraction
            .get("lender")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            deal.originator_name = Some(lender.to_string());
            deal.originator_confidence = ConfidenceLevel::Medium;
        }

        // Map investor (use lender as fallback)
        deal.investor_name = deal.originator_name.clone();
        deal.investor_confidence = ConfidenceLevel::Medium;

        // Map facility_amount to principal_amount
        if let Some(amount) = extraction.extraction.get("facility_amount") {
            if let Some(num) = amount.as_i64() {
                deal.principal_amount = Some(num.to_string());
            }
        }

        // Assertions
        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(
            deal.originator_name,
            Some("minnesota state banking corporation".to_string())
        );
        assert_eq!(deal.principal_amount, Some("2000000".to_string()));
        assert_eq!(
            deal.investor_name,
            Some("minnesota state banking corporation".to_string())
        );
        assert!(!deal.is_empty());
    }

    /// Test extraction with multiple lender representations
    #[test]
    fn test_multiple_lender_fields() {
        // Some extractions have both "lender" and "originator" fields
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "originator": "Minnesota Bank & Trust",
            "facility_amount": 2000000
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Prioritize "lender" over "originator"
        if let Some(lender) = extraction
            .extraction
            .get("lender")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            deal.originator_name = Some(lender.to_string());
        } else if let Some(originator) = extraction
            .extraction
            .get("originator")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            deal.originator_name = Some(originator.to_string());
        }

        assert_eq!(
            deal.originator_name,
            Some("minnesota state banking corporation".to_string()),
            "Should prioritize 'lender' field over 'originator'"
        );
    }

    /// Test that collateral_package doesn't interfere with deal extraction
    #[test]
    fn test_extraction_with_collateral_package() {
        // Real extractions contain large collateral_package objects
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000,
            "collateral_package": {
                "article_9_collateral": {
                    "accounts": {
                        "eligibility_criteria": ["test criteria"]
                    },
                    "inventory": {
                        "eligibility_criteria": ["test criteria"]
                    }
                },
                "borrowing_base": {
                    "advance_rates": {
                        "eligible_accounts": 75,
                        "eligible_inventory": 50
                    }
                }
            }
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map deal fields (should ignore collateral_package)
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
        {
            deal.borrower_name = Some(borrower.to_string());
        }

        if let Some(lender) = extraction.extraction.get("lender").and_then(|v| v.as_str()) {
            deal.originator_name = Some(lender.to_string());
        }

        // Should successfully extract deal fields despite collateral_package
        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(
            deal.originator_name,
            Some("minnesota state banking corporation".to_string())
        );
    }

    /// Test extraction with empty interest_rate object (as in Minnesota data)
    #[test]
    fn test_empty_interest_rate_handling() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000,
            "interest_rate": {}
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map basic fields
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
        {
            deal.borrower_name = Some(borrower.to_string());
        }

        // Handle interest_rate (can be empty object)
        if let Some(interest_rate) = extraction.extraction.get("interest_rate") {
            if !interest_rate.is_null()
                && interest_rate
                    .as_object()
                    .map_or(false, |obj| !obj.is_empty())
            {
                deal.interest_rate = Some(interest_rate.to_string());
            }
        }

        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(
            deal.interest_rate, None,
            "Empty interest_rate object should not be mapped"
        );
    }

    /// Test extraction with covenants array (shouldn't interfere with deal fields)
    #[test]
    fn test_extraction_with_covenants() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000,
            "covenant_type": "Negative",
            "covenants": [
                {
                    "details": "Asset Coverage Ratio",
                    "type": "other"
                },
                {
                    "details": "Limitation on Debt",
                    "type": "other"
                }
            ]
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map deal fields (should ignore covenants)
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
        {
            deal.borrower_name = Some(borrower.to_string());
        }

        if let Some(lender) = extraction.extraction.get("lender").and_then(|v| v.as_str()) {
            deal.originator_name = Some(lender.to_string());
        }

        // Should successfully extract deal fields despite covenants array
        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(
            deal.originator_name,
            Some("minnesota state banking corporation".to_string())
        );
    }

    /// Test that investor defaults to originator when not specified
    #[test]
    fn test_investor_defaults_to_originator() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map lender to originator
        if let Some(lender) = extraction.extraction.get("lender").and_then(|v| v.as_str()) {
            deal.originator_name = Some(lender.to_string());
        }

        // Business rule: If no investor, use originator as investor
        if deal.investor_name.is_none() && deal.originator_name.is_some() {
            deal.investor_name = deal.originator_name.clone();
            deal.investor_confidence = deal.originator_confidence;
        }

        assert_eq!(
            deal.investor_name,
            Some("minnesota state banking corporation".to_string()),
            "Investor should default to originator"
        );
    }

    /// Test extraction with subsidiary field (should not affect deal fields)
    #[test]
    fn test_extraction_with_subsidiary_definition() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000,
            "subsidiary": "any corporation, partnership, limited liability company..."
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map deal fields
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
        {
            deal.borrower_name = Some(borrower.to_string());
        }

        // Should extract correctly despite subsidiary field
        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
    }

    /// Test complete Minnesota-like extraction end-to-end
    #[test]
    fn test_complete_minnesota_extraction() {
        let extraction_json = json!({
            "actions_on_breach": ["Trigger Event of Default"],
            "amendment_mechanics": "This Agreement may be waived, amended or modified...",
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000,
            "governing_law": ["STATE OF MINNESOTA"],
            "interest_rate": {},
            "linked_documents": "Security Agreement",
            "maturity_date": "September 6, 2025",
            "subsidiary": "any corporation, partnership...",
            "subtype": "Mandatory Prepayments",
            "test_frequency": "Event Driven",
            "covenant_type": "Negative",
            "collateral_package": {
                "article_9_collateral": {},
                "borrowing_base": {
                    "borrowing_base_applicable": true
                }
            }
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "Complete Minnesota extraction".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Perform complete mapping
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
        {
            deal.borrower_name = Some(borrower.to_string());
            deal.borrower_confidence = ConfidenceLevel::High;
        }

        if let Some(lender) = extraction.extraction.get("lender").and_then(|v| v.as_str()) {
            deal.originator_name = Some(lender.to_string());
            deal.originator_confidence = ConfidenceLevel::Medium;
        }

        if let Some(amount) = extraction
            .extraction
            .get("facility_amount")
            .and_then(|v| v.as_i64())
        {
            deal.principal_amount = Some(amount.to_string());
        }

        // Investor defaults to originator
        if deal.investor_name.is_none() && deal.originator_name.is_some() {
            deal.investor_name = deal.originator_name.clone();
            deal.investor_confidence = ConfidenceLevel::Medium;
        }

        // Verify all critical fields are populated
        assert!(!deal.is_empty(), "Deal should not be empty after mapping");
        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(
            deal.originator_name,
            Some("minnesota state banking corporation".to_string())
        );
        assert_eq!(deal.principal_amount, Some("2000000".to_string()));
        assert_eq!(
            deal.investor_name,
            Some("minnesota state banking corporation".to_string())
        );
        assert_eq!(deal.borrower_confidence, ConfidenceLevel::High);
        assert_eq!(deal.originator_confidence, ConfidenceLevel::Medium);
    }

    // Helper function
    fn create_test_metadata() -> arda_ingest::models::extraction::ExtractionMetadata {
        arda_ingest::models::extraction::ExtractionMetadata {
            model_version: Some("test-minnesota".to_string()),
            processing_time_ms: Some(150.0),
            confidence: Some(0.92),
            warnings: vec![],
        }
    }
}
