use tracing::{debug, info};

/// Result of entity name normalization
#[derive(Debug, Clone)]
pub struct EntityMatch {
    pub normalized_name: String,
    pub confidence: f64,
    pub match_method: String,
}

pub struct CollateralEntityMatcher;

impl CollateralEntityMatcher {
    /// Match and normalize entity name
    ///
    /// Extracts core entity name by removing titles and roles.
    /// Examples:
    /// - "JPMorgan Chase Bank, N.A., as Administrative Agent" → "JPMorgan Chase Bank, N.A."
    /// - "XPEL, Inc. (the \"Borrower\")" → "XPEL, Inc."
    ///
    /// # Arguments
    /// * `entity_name` - Entity name extracted from document
    /// * `entity_type` - Type hint: "grantor" or "secured_party"
    ///
    /// # Returns
    /// EntityMatch with normalized name and confidence score
    pub fn match_entity(entity_name: &str, entity_type: &str) -> EntityMatch {
        debug!(
            "Normalizing entity name: '{}' (type: {})",
            entity_name, entity_type
        );

        let normalized = Self::normalize_text(entity_name);
        let core_name = Self::extract_core_name(&normalized, entity_type);

        // Calculate confidence based on whether title was successfully removed
        let confidence = if core_name != normalized {
            0.95 // High confidence - title/role was detected and removed
        } else {
            0.75 // Medium confidence - no title found, using direct name
        };

        let match_method = if confidence > 0.90 {
            "title_extraction"
        } else {
            "direct"
        };

        info!(
            "Normalized entity: '{}' → '{}' (confidence: {:.2}, method: {})",
            entity_name, core_name, confidence, match_method
        );

        EntityMatch {
            normalized_name: core_name,
            confidence,
            match_method: match_method.to_string(),
        }
    }

    /// Extract core entity name by removing titles and roles
    fn extract_core_name(text: &str, _entity_type: &str) -> String {
        let mut cleaned = text.to_string();

        // Remove secured party titles (case-insensitive)
        let secured_party_titles = [
            ", as administrative agent",
            ", as collateral agent",
            ", as security agent",
            ", as facility agent",
            ", as lender",
            ", as the administrative agent",
            ", as the collateral agent",
            ", acting as administrative agent",
            ", in its capacity as administrative agent",
        ];

        for title in &secured_party_titles {
            cleaned = cleaned.replace(title, "");
        }

        // Remove grantor/borrower designations (case-insensitive)
        let grantor_designations = [
            " (the \"borrower\")",
            " (\"borrower\")",
            " (borrower)",
            " (the \"grantor\")",
            " (\"grantor\")",
            " (grantor)",
            " (the \"pledgor\")",
            " (\"pledgor\")",
            " (pledgor)",
            " (the \"obligor\")",
            " (\"obligor\")",
            " (obligor)",
            " (the \"company\")",
            " (\"company\")",
            ", the borrower",
            ", a borrower",
            ", the grantor",
            ", a grantor",
        ];

        for designation in &grantor_designations {
            cleaned = cleaned.replace(designation, "");
        }

        // Trim and normalize whitespace
        cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

        cleaned.trim().to_string()
    }

    /// Normalize text for comparison (lowercase, trim, collapse whitespace)
    fn normalize_text(text: &str) -> String {
        text.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_administrative_agent_removal() {
        let result = CollateralEntityMatcher::match_entity(
            "JPMorgan Chase Bank, N.A., as Administrative Agent",
            "secured_party",
        );
        assert_eq!(result.normalized_name, "jpmorgan chase bank, n.a.");
        assert_eq!(result.confidence, 0.95);
        assert_eq!(result.match_method, "title_extraction");
    }

    #[test]
    fn test_borrower_designation_removal() {
        let result =
            CollateralEntityMatcher::match_entity("XPEL, Inc. (the \"Borrower\")", "grantor");
        assert_eq!(result.normalized_name, "xpel, inc.");
        assert_eq!(result.confidence, 0.95);
        assert_eq!(result.match_method, "title_extraction");
    }

    #[test]
    fn test_collateral_agent_removal() {
        let result = CollateralEntityMatcher::match_entity(
            "Bank of America, N.A., as Collateral Agent",
            "secured_party",
        );
        assert_eq!(result.normalized_name, "bank of america, n.a.");
        assert_eq!(result.confidence, 0.95);
    }

    #[test]
    fn test_no_title_direct_name() {
        let result = CollateralEntityMatcher::match_entity("Wells Fargo Bank", "secured_party");
        assert_eq!(result.normalized_name, "wells fargo bank");
        assert_eq!(result.confidence, 0.75);
        assert_eq!(result.match_method, "direct");
    }

    #[test]
    fn test_grantor_designation() {
        let result =
            CollateralEntityMatcher::match_entity("Dunkin' Donuts, Inc., a Borrower", "grantor");
        assert_eq!(result.normalized_name, "dunkin' donuts, inc.");
        assert_eq!(result.confidence, 0.95);
    }

    #[test]
    fn test_multiple_whitespace_normalization() {
        let result =
            CollateralEntityMatcher::match_entity("  Bank  of  America  ", "secured_party");
        assert_eq!(result.normalized_name, "bank of america");
    }

    #[test]
    fn test_text_normalization() {
        let normalized = CollateralEntityMatcher::normalize_text("  XPEL,   Inc.  ");
        assert_eq!(normalized, "xpel, inc.");
    }
}
