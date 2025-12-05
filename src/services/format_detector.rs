use serde::{Deserialize, Serialize};
use tracing::{debug, info};

/// Detected loan tape format type
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanTapeFormat {
    /// Traditional loan tape format with fields like "Loan ID", "Loan Amount", "Interest Rate"
    Traditional,
    /// ARDA database schema format with fields like "originator_name", "principal_amount", "interest_rate_bps"
    Arda,
    /// Mixed format containing fields from both traditional and ARDA formats
    Mixed,
    /// Unknown or custom format that doesn't match known patterns
    Unknown,
}

impl LoanTapeFormat {
    /// Get a human-readable description of the format
    pub fn description(&self) -> &str {
        match self {
            Self::Traditional => "Traditional loan tape format (Loan ID, Loan Amount, etc.)",
            Self::Arda => "ARDA database format (originator_name, principal_amount, etc.)",
            Self::Mixed => "Mixed format (combination of traditional and ARDA fields)",
            Self::Unknown => "Unknown or custom format",
        }
    }
}

/// Service for detecting loan tape CSV format
pub struct FormatDetector;

impl FormatDetector {
    /// Normalize a field name for comparison (lowercase, no spaces/underscores/dashes)
    fn normalize(s: &str) -> String {
        s.to_lowercase()
            .replace(" ", "")
            .replace("_", "")
            .replace("-", "")
    }

    /// Detect the format of a loan tape based on CSV headers
    ///
    /// # Arguments
    /// * `headers` - The CSV column headers
    ///
    /// # Returns
    /// The detected format type
    pub fn detect_format(headers: &[String]) -> LoanTapeFormat {
        info!("Detecting loan tape format from {} headers", headers.len());
        debug!("Headers: {:?}", headers);

        // Normalize all headers for comparison
        let normalized_headers: Vec<String> = headers.iter().map(|h| Self::normalize(h)).collect();

        // Check for ARDA format indicators (database schema field names)
        let arda_indicators = [
            "originatorname",
            "investorname",
            "borrowername",
            "interestratebps",
            "principalamount",
            "outstandingbalance",
            "dealstatus",
            "originatedat",
        ];

        let arda_matches = normalized_headers
            .iter()
            .filter(|h| arda_indicators.contains(&h.as_str()))
            .count();

        // Check for traditional loan tape indicators
        let traditional_indicators = [
            "loanid",
            "loanamount",
            "interestrate",
            "apr",
            "originationdate",
            "asofdate",
            "loanagejmob",
            "beginningbalance",
            "endingbalance",
        ];

        let traditional_matches = normalized_headers
            .iter()
            .filter(|h| traditional_indicators.contains(&h.as_str()))
            .count();

        // Determine format based on indicator matches
        let format = match (arda_matches, traditional_matches) {
            // Strong ARDA indicators (3+ matches), few or no traditional indicators
            (arda, trad) if arda >= 3 && trad <= 1 => LoanTapeFormat::Arda,
            
            // Strong traditional indicators (3+ matches), few or no ARDA indicators
            (arda, trad) if trad >= 3 && arda <= 1 => LoanTapeFormat::Traditional,
            
            // Both have significant matches - mixed format
            (arda, trad) if arda >= 2 && trad >= 2 => LoanTapeFormat::Mixed,
            
            // Some ARDA indicators present
            (arda, _) if arda >= 2 => LoanTapeFormat::Arda,
            
            // Some traditional indicators present
            (_, trad) if trad >= 2 => LoanTapeFormat::Traditional,
            
            // Not enough matches to determine format
            _ => LoanTapeFormat::Unknown,
        };

        info!(
            "Detected format: {:?} (ARDA indicators: {}, Traditional indicators: {})",
            format, arda_matches, traditional_matches
        );
        debug!("Format description: {}", format.description());

        format
    }

    /// Check if the format supports a specific field (by any name variation)
    ///
    /// This can be used to provide helpful error messages when required fields are missing
    #[allow(dead_code)]
    pub fn has_field(headers: &[String], field_variations: &[&str]) -> bool {
        let normalized_headers: Vec<String> = headers.iter().map(|h| Self::normalize(h)).collect();

        field_variations.iter().any(|variation| {
            let normalized_variation = Self::normalize(variation);
            normalized_headers.contains(&normalized_variation)
        })
    }

    /// Get a list of missing fields from a set of expected field variations
    ///
    /// Returns field names that are not present in the headers
    #[allow(dead_code)]
    pub fn get_missing_fields(
        headers: &[String],
        expected_fields: &[(&str, &[&str])], // (field_name, variations)
    ) -> Vec<String> {
        let mut missing = Vec::new();

        for (field_name, variations) in expected_fields {
            if !Self::has_field(headers, variations) {
                missing.push(field_name.to_string());
            }
        }

        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_arda_format() {
        let headers = vec![
            "originator_name".to_string(),
            "investor_name".to_string(),
            "borrower_name".to_string(),
            "principal_amount".to_string(),
            "outstanding_balance".to_string(),
            "interest_rate_bps".to_string(),
            "deal_status".to_string(),
            "originated_at".to_string(),
        ];

        let format = FormatDetector::detect_format(&headers);
        assert_eq!(format, LoanTapeFormat::Arda);
    }

    #[test]
    fn test_detect_traditional_format() {
        let headers = vec![
            "Loan ID".to_string(),
            "Loan Amount".to_string(),
            "Interest Rate".to_string(),
            "Origination Date".to_string(),
            "Beginning Balance".to_string(),
            "Ending Balance".to_string(),
        ];

        let format = FormatDetector::detect_format(&headers);
        assert_eq!(format, LoanTapeFormat::Traditional);
    }

    #[test]
    fn test_detect_mixed_format() {
        let headers = vec![
            "Loan ID".to_string(),
            "originator_name".to_string(),
            "investor_name".to_string(),
            "Loan Amount".to_string(),
            "interest_rate_bps".to_string(),
        ];

        let format = FormatDetector::detect_format(&headers);
        assert_eq!(format, LoanTapeFormat::Mixed);
    }

    #[test]
    fn test_has_field() {
        let headers = vec![
            "originator_name".to_string(),
            "Principal Amount".to_string(),
        ];

        assert!(FormatDetector::has_field(
            &headers,
            &["originator_name", "Originator Name", "Originator"]
        ));

        assert!(FormatDetector::has_field(
            &headers,
            &["principal_amount", "Principal Amount", "Loan Amount"]
        ));

        assert!(!FormatDetector::has_field(&headers, &["investor_id"]));
    }

    #[test]
    fn test_normalize() {
        assert_eq!(
            FormatDetector::normalize("Originator Name"),
            "originatorname"
        );
        assert_eq!(
            FormatDetector::normalize("interest_rate_bps"),
            "interestratebps"
        );
        assert_eq!(FormatDetector::normalize("Loan-to-Value"), "loantovalue");
    }
}

