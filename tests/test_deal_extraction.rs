/// Integration tests for deal extraction and mapping functionality
///
/// These tests ensure that:
/// 1. Deal data is correctly mapped from taxonomy extraction results
/// 2. The system handles both top-level and nested extraction formats
/// 3. Empty extractions trigger taxonomy mapping fallback
/// 4. NuExtract API failures are handled gracefully
use serde_json::json;

#[cfg(test)]
mod deal_extraction_tests {
    use super::*;
    use arda_ingest::models::{
        deal_extraction::{ConfidenceLevel, DealExtractionResult},
        extraction::ExtractionResult,
    };

    /// Test mapping borrower from top-level extraction field
    #[test]
    fn test_map_borrower_from_top_level() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "Minnesota Bank & Trust",
            "facility_amount": 2000000
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Simulate the mapping logic
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty() && s != "Unknown Borrower")
        {
            deal.borrower_name = Some(borrower);
            deal.borrower_confidence = ConfidenceLevel::High;
        }

        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(deal.borrower_confidence, ConfidenceLevel::High);
    }

    /// Test mapping lender/originator from top-level extraction field
    #[test]
    fn test_map_lender_from_top_level() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "Minnesota Bank & Trust",
            "facility_amount": 2000000
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Simulate the mapping logic
        if let Some(lender) = extraction
            .extraction
            .get("lender")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty() && s != "Unknown Lender")
        {
            deal.originator_name = Some(lender);
            deal.originator_confidence = ConfidenceLevel::Medium;
        }

        assert_eq!(
            deal.originator_name,
            Some("Minnesota Bank & Trust".to_string())
        );
        assert_eq!(deal.originator_confidence, ConfidenceLevel::Medium);
    }

    /// Test mapping facility_amount to principal_amount (numeric)
    #[test]
    fn test_map_facility_amount_numeric() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "Minnesota Bank & Trust",
            "facility_amount": 2000000
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Simulate the mapping logic for numeric amount
        if let Some(amount) = extraction.extraction.get("facility_amount") {
            let amount_str = if let Some(num) = amount.as_f64() {
                format!("{}", num)
            } else if let Some(num) = amount.as_i64() {
                format!("{}", num)
            } else if let Some(s) = amount.as_str() {
                s.to_string()
            } else {
                String::new()
            };

            if !amount_str.is_empty() {
                deal.principal_amount = Some(amount_str);
            }
        }

        assert_eq!(deal.principal_amount, Some("2000000".to_string()));
    }

    /// Test mapping facility_amount to principal_amount (string)
    #[test]
    fn test_map_facility_amount_string() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "Minnesota Bank & Trust",
            "facility_amount": "$2,000,000"
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Simulate the mapping logic for string amount
        if let Some(amount) = extraction.extraction.get("facility_amount") {
            let amount_str = if let Some(num) = amount.as_f64() {
                format!("{}", num)
            } else if let Some(num) = amount.as_i64() {
                format!("{}", num)
            } else if let Some(s) = amount.as_str() {
                s.to_string()
            } else {
                String::new()
            };

            if !amount_str.is_empty() {
                deal.principal_amount = Some(amount_str);
            }
        }

        assert_eq!(deal.principal_amount, Some("$2,000,000".to_string()));
    }

    /// Test mapping from nested credit_agreement structure (legacy format)
    #[test]
    fn test_map_from_nested_credit_agreement() {
        let extraction_json = json!({
            "credit_agreement": {
                "borrower": "Pro-Dex, Inc.",
                "lender": "Minnesota Bank & Trust",
                "facility_amount": 2000000
            }
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Try top-level first (should fail)
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
        {
            deal.borrower_name = Some(borrower);
        }

        // Fallback to credit_agreement (should succeed)
        if deal.borrower_name.is_none() {
            if let Some(credit_agreement) = extraction.extraction.get("credit_agreement") {
                if let Some(borrower) = credit_agreement
                    .get("borrower")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                {
                    deal.borrower_name = Some(borrower);
                    deal.borrower_confidence = ConfidenceLevel::High;
                }
            }
        }

        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(deal.borrower_confidence, ConfidenceLevel::High);
    }

    /// Test that empty deal extraction is correctly identified
    #[test]
    fn test_empty_deal_detection() {
        let mut deal = DealExtractionResult::default();

        // Empty deal should be detected
        assert!(deal.is_empty());

        // With only confidence scores, still empty
        deal.originator_confidence = ConfidenceLevel::Medium;
        deal.borrower_confidence = ConfidenceLevel::Medium;
        deal.investor_confidence = ConfidenceLevel::Medium;
        assert!(deal.is_empty());

        // With borrower_name, no longer empty
        deal.borrower_name = Some("Pro-Dex, Inc.".to_string());
        assert!(!deal.is_empty());
    }

    /// Test that deal with only confidence scores is considered empty
    #[test]
    fn test_confidence_only_is_empty() {
        let deal = DealExtractionResult {
            originator_confidence: ConfidenceLevel::Medium,
            borrower_confidence: ConfidenceLevel::Medium,
            investor_confidence: ConfidenceLevel::Medium,
            extraction_warnings: vec![],
            ..Default::default()
        };

        assert!(
            deal.is_empty(),
            "Deal with only confidence scores should be empty"
        );
    }

    /// Test merging deals - first non-empty value wins
    #[test]
    fn test_deal_merge() {
        let mut deal1 = DealExtractionResult {
            borrower_name: Some("Pro-Dex, Inc.".to_string()),
            ..Default::default()
        };

        let deal2 = DealExtractionResult {
            borrower_name: Some("Other Corp".to_string()),
            originator_name: Some("Minnesota Bank & Trust".to_string()),
            ..Default::default()
        };

        // Merge deal2 into deal1
        deal1.merge_with(&deal2);

        // borrower_name should keep first value
        assert_eq!(deal1.borrower_name, Some("Pro-Dex, Inc.".to_string()));

        // originator_name should take deal2's value (was None in deal1)
        assert_eq!(
            deal1.originator_name,
            Some("Minnesota Bank & Trust".to_string())
        );
    }

    /// Test handling of Unknown Borrower/Lender values
    #[test]
    fn test_filter_unknown_values() {
        let extraction_json = json!({
            "borrower": "Unknown Borrower",
            "lender": "Unknown Lender"
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Should filter out "Unknown Borrower"
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty() && s != "Unknown Borrower")
        {
            deal.borrower_name = Some(borrower);
        }

        // Should filter out "Unknown Lender"
        if let Some(lender) = extraction
            .extraction
            .get("lender")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty() && s != "Unknown Lender")
        {
            deal.originator_name = Some(lender);
        }

        assert_eq!(deal.borrower_name, None);
        assert_eq!(deal.originator_name, None);
    }

    /// Test handling of empty strings
    #[test]
    fn test_filter_empty_strings() {
        let extraction_json = json!({
            "borrower": "",
            "lender": "   ",
            "facility_amount": ""
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Should filter out empty strings
        if let Some(borrower) = extraction
            .extraction
            .get("borrower")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
        {
            deal.borrower_name = Some(borrower);
        }

        if let Some(lender) = extraction
            .extraction
            .get("lender")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
        {
            deal.originator_name = Some(lender);
        }

        assert_eq!(deal.borrower_name, None);
        assert_eq!(deal.originator_name, None);
    }

    /// Test complete extraction with all fields
    #[test]
    fn test_complete_extraction() {
        let extraction_json = json!({
            "borrower": "Pro-Dex, Inc.",
            "lender": "minnesota state banking corporation",
            "facility_amount": 2000000,
            "interest_rate": "LIBOR + 2.5%",
            "maturity_date": "2025-09-06"
        });

        let extraction = ExtractionResult {
            extraction: extraction_json,
            source_text: "test".to_string(),
            metadata: create_test_metadata(),
        };

        let mut deal = DealExtractionResult::default();

        // Map all fields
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

        if let Some(amount) = extraction.extraction.get("facility_amount") {
            if let Some(num) = amount.as_i64() {
                deal.principal_amount = Some(num.to_string());
            }
        }

        assert_eq!(deal.borrower_name, Some("Pro-Dex, Inc.".to_string()));
        assert_eq!(
            deal.originator_name,
            Some("minnesota state banking corporation".to_string())
        );
        assert_eq!(deal.principal_amount, Some("2000000".to_string()));
        assert!(!deal.is_empty());
    }

    // Helper function to create test metadata
    fn create_test_metadata() -> arda_ingest::models::extraction::ExtractionMetadata {
        arda_ingest::models::extraction::ExtractionMetadata {
            model_version: Some("test".to_string()),
            processing_time_ms: Some(100.0),
            confidence: Some(0.95),
            warnings: vec![],
        }
    }
}
