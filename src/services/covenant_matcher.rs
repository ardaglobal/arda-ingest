use strsim::jaro_winkler;
use tracing::{debug, info, warn};

/// Predefined covenant subtypes from covenant_categories_and_examples.md
/// Grouped by covenant type for validation and context
pub const COVENANT_SUBTYPES: &[(&str, &str)] = &[
    // Financial (5)
    ("Financial", "Leverage Ratio"),
    ("Financial", "Interest Coverage Ratio"),
    ("Financial", "Fixed Charge Coverage Ratio"),
    ("Financial", "Minimum Liquidity"),
    ("Financial", "Net Worth Covenant"),
    // Reporting (5)
    ("Reporting", "Annual Financial Statements"),
    ("Reporting", "Quarterly Financial Statements"),
    ("Reporting", "Compliance Certificate"),
    ("Reporting", "Borrowing Base Certificate"),
    ("Reporting", "Collateral Reports"),
    // Affirmative (5)
    ("Affirmative", "Maintain Insurance"),
    ("Affirmative", "Pay Taxes"),
    ("Affirmative", "Maintain Books and Records"),
    ("Affirmative", "Preserve Corporate Existence"),
    ("Affirmative", "Access Rights"),
    // Negative (5)
    ("Negative", "Indebtedness Limitations"),
    ("Negative", "Asset Dispositions"),
    ("Negative", "Restricted Payments"),
    ("Negative", "Liens"),
    ("Negative", "Mergers and Acquisitions"),
    // Operational (5)
    ("Operational", "Borrowing Base Eligibility"),
    ("Operational", "Concentration Limits"),
    ("Operational", "Appraisal Requirements"),
    ("Operational", "Cash Dominion"),
    ("Operational", "No Double Pledging"),
    // Consent (3)
    ("Consent", "Change of Control"),
    ("Consent", "Material Contracts"),
    ("Consent", "Litigation Notices"),
    // Performance (4)
    ("Performance", "Vintage Performance Tests"),
    ("Performance", "Roll Rate Triggers"),
    ("Performance", "Charge-Off Thresholds"),
    ("Performance", "Utilization Thresholds"),
];

/// Match quality threshold levels
pub const EXACT_MATCH_THRESHOLD: f64 = 1.0;
pub const HIGH_CONFIDENCE_THRESHOLD: f64 = 0.90;
pub const MEDIUM_CONFIDENCE_THRESHOLD: f64 = 0.75;

/// Result of fuzzy matching a covenant subtype
#[derive(Debug, Clone)]
pub struct CovenantMatch {
    pub matched_subtype: String,
    pub confidence_score: f64,
    pub match_method: String,
    pub requires_review: bool,
}

/// Service for matching covenant subtypes against predefined categories
pub struct CovenantMatcher;

impl CovenantMatcher {
    /// Match a covenant subtype against predefined categories
    ///
    /// Uses Jaro-Winkler algorithm for fuzzy string matching.
    /// Optimized to only compare against subtypes of the same covenant type.
    ///
    /// # Arguments
    /// * `extracted_subtype` - Subtype extracted from document
    /// * `covenant_type` - Covenant type for category filtering
    ///
    /// # Returns
    /// CovenantMatch with best match and confidence score
    pub fn match_subtype(extracted_subtype: &str, covenant_type: &str) -> CovenantMatch {
        let normalized_input = Self::normalize_text(extracted_subtype);
        let type_lower = covenant_type.to_lowercase();

        debug!(
            "Matching covenant subtype: '{}' (type: {})",
            extracted_subtype, covenant_type
        );

        // OPTIMIZATION: Filter to only subtypes matching the covenant type (reduces from 32 to ~5-7 comparisons)
        let matching_subtypes: Vec<&(&str, &str)> = COVENANT_SUBTYPES
            .iter()
            .filter(|(category, _)| category.to_lowercase() == type_lower)
            .collect();

        // Fallback to all subtypes if no type-specific matches found
        let subtypes_to_check: Vec<&(&str, &str)> = if matching_subtypes.is_empty() {
            debug!(
                "No subtypes found for type '{}', checking all subtypes",
                covenant_type
            );
            COVENANT_SUBTYPES.iter().collect()
        } else {
            debug!(
                "Checking {} subtypes for type '{}'",
                matching_subtypes.len(),
                covenant_type
            );
            matching_subtypes
        };

        // First pass: exact match (case-insensitive) - early exit for performance
        for (_, subtype) in &subtypes_to_check {
            let normalized_subtype = Self::normalize_text(subtype);
            if normalized_input == normalized_subtype {
                info!(
                    "Exact match found: '{}' -> '{}'",
                    extracted_subtype, subtype
                );
                return CovenantMatch {
                    matched_subtype: subtype.to_string(),
                    confidence_score: EXACT_MATCH_THRESHOLD,
                    match_method: "exact".to_string(),
                    requires_review: false,
                };
            }
        }

        // Second pass: fuzzy matching (only against filtered subtypes)
        let mut best_match: Option<(&str, f64)> = None;

        for (_, subtype) in &subtypes_to_check {
            let normalized_subtype = Self::normalize_text(subtype);

            // Calculate Jaro-Winkler similarity
            let score = jaro_winkler(&normalized_input, &normalized_subtype);

            debug!(
                "  '{}' vs '{}': score={:.3}",
                extracted_subtype, subtype, score
            );

            if best_match.is_none() || score > best_match.unwrap().1 {
                best_match = Some((subtype, score));
            }
        }

        match best_match {
            Some((subtype, score)) => {
                let requires_review = score < HIGH_CONFIDENCE_THRESHOLD;
                let match_method = if score >= HIGH_CONFIDENCE_THRESHOLD {
                    "fuzzy_high"
                } else if score >= MEDIUM_CONFIDENCE_THRESHOLD {
                    "fuzzy_medium"
                } else {
                    "fuzzy_low"
                };

                info!(
                    "Fuzzy match: '{}' -> '{}' (score: {:.3}, method: {})",
                    extracted_subtype, subtype, score, match_method
                );

                if requires_review {
                    warn!(
                        "Low confidence match requires review: '{}' -> '{}' ({:.3})",
                        extracted_subtype, subtype, score
                    );
                }

                CovenantMatch {
                    matched_subtype: subtype.to_string(),
                    confidence_score: score,
                    match_method: match_method.to_string(),
                    requires_review,
                }
            }
            None => {
                warn!(
                    "No match found for covenant subtype: '{}'",
                    extracted_subtype
                );
                CovenantMatch {
                    matched_subtype: extracted_subtype.to_string(),
                    confidence_score: 0.0,
                    match_method: "no_match".to_string(),
                    requires_review: true,
                }
            }
        }
    }

    /// Normalize text for comparison (lowercase, trim, collapse whitespace)
    fn normalize_text(text: &str) -> String {
        text.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Get all subtypes for a given covenant type
    #[cfg(test)]
    pub fn get_subtypes_for_type(covenant_type: &str) -> Vec<String> {
        let type_lower = covenant_type.to_lowercase();
        COVENANT_SUBTYPES
            .iter()
            .filter(|(category, _)| category.to_lowercase() == type_lower)
            .map(|(_, subtype)| subtype.to_string())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exact_match() {
        let result = CovenantMatcher::match_subtype("Leverage Ratio", "Financial");
        assert_eq!(result.confidence_score, 1.0);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
        assert_eq!(result.match_method, "exact");
        assert!(!result.requires_review);
    }

    #[test]
    fn test_case_insensitive() {
        let result = CovenantMatcher::match_subtype("leverage ratio", "Financial");
        assert_eq!(result.confidence_score, 1.0);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
        assert_eq!(result.match_method, "exact");
    }

    #[test]
    fn test_case_uppercase() {
        let result = CovenantMatcher::match_subtype("LEVERAGE RATIO", "Financial");
        assert_eq!(result.confidence_score, 1.0);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
    }

    #[test]
    fn test_extra_whitespace() {
        let result = CovenantMatcher::match_subtype("  Leverage   Ratio  ", "Financial");
        assert_eq!(result.confidence_score, 1.0);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
    }

    #[test]
    fn test_fuzzy_match_high_confidence() {
        // "Leverage Ratios" (plural) should match "Leverage Ratio"
        let result = CovenantMatcher::match_subtype("Leverage Ratios", "Financial");
        assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
        assert!(!result.requires_review);
    }

    #[test]
    fn test_fuzzy_match_medium_confidence() {
        // "Lverage Ratio" (typo) should match with medium-high confidence
        let result = CovenantMatcher::match_subtype("Lverage Ratio", "Financial");
        assert!(result.confidence_score >= MEDIUM_CONFIDENCE_THRESHOLD);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
    }

    #[test]
    fn test_category_boost() {
        // "Maintain Insurance Coverage" should match "Maintain Insurance" (Affirmative)
        // Category boost should help match within the correct category
        let result = CovenantMatcher::match_subtype("Maintain Insurance Coverage", "Affirmative");
        assert_eq!(result.matched_subtype, "Maintain Insurance");
        assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
    }

    #[test]
    fn test_fuzzy_match_typo() {
        // "Leverge Ratio" (typo) should still match
        let result = CovenantMatcher::match_subtype("Leverge Ratio", "Financial");
        assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
        assert_eq!(result.matched_subtype, "Leverage Ratio");
    }

    #[test]
    fn test_abbreviation_fccr() {
        // "FCCR" should match "Fixed Charge Coverage Ratio"
        let result = CovenantMatcher::match_subtype("FCCR", "Financial");
        // This might not be high confidence due to very different lengths
        assert_eq!(result.matched_subtype, "Fixed Charge Coverage Ratio");
    }

    #[test]
    fn test_partial_match() {
        // "Pay Tax" should match "Pay Taxes" (close match with plural)
        let result = CovenantMatcher::match_subtype("Pay Tax", "Affirmative");
        assert_eq!(result.matched_subtype, "Pay Taxes");
        assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
    }

    #[test]
    fn test_no_match_unknown_covenant() {
        let result = CovenantMatcher::match_subtype("CompletelyUnknownCovenant", "Financial");
        assert!(result.confidence_score < MEDIUM_CONFIDENCE_THRESHOLD);
        assert!(result.requires_review);
        assert_eq!(result.match_method, "fuzzy_low");
    }

    #[test]
    fn test_reporting_covenant() {
        let result = CovenantMatcher::match_subtype("Compliance Certificate", "Reporting");
        assert_eq!(result.confidence_score, 1.0);
        assert_eq!(result.matched_subtype, "Compliance Certificate");
    }

    #[test]
    fn test_negative_covenant() {
        let result = CovenantMatcher::match_subtype("Restricted Payments", "Negative");
        assert_eq!(result.confidence_score, 1.0);
        assert_eq!(result.matched_subtype, "Restricted Payments");
    }

    #[test]
    fn test_get_subtypes_for_type() {
        let financial_subtypes = CovenantMatcher::get_subtypes_for_type("Financial");
        assert_eq!(financial_subtypes.len(), 5);
        assert!(financial_subtypes.contains(&"Leverage Ratio".to_string()));
        assert!(financial_subtypes.contains(&"Interest Coverage Ratio".to_string()));

        let reporting_subtypes = CovenantMatcher::get_subtypes_for_type("Reporting");
        assert_eq!(reporting_subtypes.len(), 5);
        assert!(reporting_subtypes.contains(&"Compliance Certificate".to_string()));
    }

    #[test]
    fn test_normalization() {
        let normalized = CovenantMatcher::normalize_text("  LEVERAGE   RATIO  ");
        assert_eq!(normalized, "leverage ratio");
    }
}
