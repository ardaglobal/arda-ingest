use crate::{
    error::AppError,
    models::{deal_extraction::DealExtractionResult, loan_tape::CreateLoanTapeRequest},
    services::company_service::CompanyService,
};
use chrono::{DateTime, Utc};
use regex::Regex;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// Service for transforming extracted deal data into loan tape API requests
#[derive(Clone)]
pub struct DealTransformer {
    company_service: CompanyService,
}

impl DealTransformer {
    pub fn new(company_service: CompanyService) -> Self {
        Self { company_service }
    }

    /// Transform extracted deal data into a CreateLoanTapeRequest
    ///
    /// This resolves company names to UUIDs, parses amounts and dates,
    /// and validates all required fields.
    pub async fn transform(
        &self,
        extraction: &DealExtractionResult,
        originator_id_override: Option<Uuid>,
        investor_id_override: Option<Uuid>,
        auto_create_companies: bool,
    ) -> Result<(CreateLoanTapeRequest, Vec<String>), AppError> {
        let mut warnings = Vec::new();

        // Validate party extraction quality
        warnings.extend(Self::validate_party_extraction(extraction));

        // Resolve originator (required)
        let originator_id = if let Some(override_id) = originator_id_override {
            debug!("Using originator_id override: {}", override_id);
            override_id
        } else if let Some(originator_name) = &extraction.originator_name {
            if auto_create_companies {
                info!("Resolving originator: {}", originator_name);
                self.company_service
                    .get_or_create_company(
                        originator_name,
                        "originator",
                        extraction.industry.clone(),
                    )
                    .await?
            } else {
                return Err(AppError::ValidationError(
                    "Originator name provided but auto_create_companies is false".to_string(),
                ));
            }
        } else {
            return Err(AppError::ValidationError(
                "Missing originator_name or originator_id_override".to_string(),
            ));
        };

        // Resolve investor (optional)
        let investor_id = if let Some(override_id) = investor_id_override {
            debug!("Using investor_id override: {}", override_id);
            Some(override_id)
        } else if let Some(investor_name) = &extraction.investor_name {
            if auto_create_companies {
                info!("Resolving investor: {}", investor_name);
                Some(
                    self.company_service
                        .get_or_create_company(
                            investor_name,
                            "investor",
                            extraction.industry.clone(),
                        )
                        .await?,
                )
            } else {
                warnings.push(format!(
                    "Investor name '{}' provided but auto_create_companies is false",
                    investor_name
                ));
                None
            }
        } else {
            None
        };

        // Parse principal amount (required)
        let principal_amount = extraction
            .principal_amount
            .as_ref()
            .map(|s| Self::parse_currency(s))
            .ok_or_else(|| AppError::ValidationError("Missing principal_amount".to_string()))?;

        // Parse outstanding balance (default to principal if not provided)
        let outstanding_balance = extraction
            .outstanding_balance
            .as_ref()
            .map(|s| Self::parse_currency(s))
            .unwrap_or_else(|| principal_amount.clone());

        // Parse interest rate to basis points (optional - will use default if not provided)
        let interest_rate_bps = extraction
            .interest_rate
            .as_ref()
            .and_then(|s| match Self::parse_interest_rate_to_bps(s) {
                Ok(rate) => Some(rate),
                Err(e) => {
                    warnings.push(format!(
                        "Failed to parse interest rate '{}': {}. Using default 0 bps",
                        s, e
                    ));
                    None
                }
            })
            .unwrap_or_else(|| {
                warnings.push("Interest rate not provided, defaulting to 0 bps".to_string());
                0
            });

        // Parse deal status (default to "originated")
        let deal_status = extraction
            .deal_status
            .as_ref()
            .map(|s| Self::normalize_deal_status(s))
            .unwrap_or_else(|| {
                warnings.push("Deal status not provided, defaulting to 'originated'".to_string());
                "originated".to_string()
            });

        // Parse origination date (optional - will use current date if not provided)
        let originated_at = extraction
            .originated_at
            .as_ref()
            .and_then(|s| match Self::parse_date(s) {
                Ok(date) => Some(date),
                Err(e) => {
                    warnings.push(format!(
                        "Failed to parse origination date '{}': {}. Using current date",
                        s, e
                    ));
                    None
                }
            })
            .unwrap_or_else(|| {
                warnings
                    .push("Origination date not provided, defaulting to current date".to_string());
                Utc::now()
            });

        // Parse maturity date (optional)
        let maturity_date = extraction
            .maturity_date
            .as_ref()
            .and_then(|s| Self::parse_date(s).ok());

        // Parse collateral value (optional)
        let collateral_value = extraction
            .collateral_value
            .as_ref()
            .map(|s| Self::parse_currency(s));

        // Parse LTV ratio (optional)
        let ltv_ratio = extraction.ltv_ratio.as_ref().map(|s| Self::parse_ratio(s));

        // Parse DSCR (optional)
        let dscr = extraction.dscr.as_ref().map(|s| Self::parse_decimal(s));

        // Parse credit score (optional)
        let credit_score = extraction.credit_score.as_ref().and_then(|s| {
            s.parse::<i32>().ok().and_then(|score| {
                if (300..=850).contains(&score) {
                    Some(score)
                } else {
                    warnings.push(format!(
                        "Credit score {} out of valid range (300-850), ignoring",
                        score
                    ));
                    None
                }
            })
        });

        // Normalize risk level (optional)
        let risk_level = extraction
            .risk_level
            .as_ref()
            .map(|s| Self::normalize_risk_level(s));

        // Build the CreateLoanTapeRequest
        let request = CreateLoanTapeRequest {
            originator_id,
            investor_id: investor_id.unwrap_or_else(|| {
                warnings.push("No investor_id provided, using placeholder".to_string());
                Uuid::new_v4()
            }),
            principal_amount,
            outstanding_balance,
            interest_rate_bps: Some(interest_rate_bps),
            deal_status,
            originated_at: Some(originated_at),
            custom_deal_id: extraction.custom_deal_id.clone(),
            title: extraction.title.clone(),
            description: extraction.description.clone(),
            asset_class: extraction.asset_class.clone(),
            industry: extraction.industry.clone(),
            region: extraction.region.clone(),
            risk_level,
            maturity_date,
            payment_frequency: extraction.payment_frequency.clone(),
            collateral_type: extraction.collateral_type.clone(),
            collateral_value,
            ltv_ratio: ltv_ratio.and_then(|s| s.parse::<f64>().ok()),
            dscr: dscr.and_then(|s| s.parse::<f64>().ok()),
            credit_score,
            proof_included: None,
            state_transition_hash: None,
        };

        Ok((request, warnings))
    }

    /// Parse currency string to normalized string format
    /// Handles: "$1,000,000", "1000000.00", "1M", etc.
    fn parse_currency(input: &str) -> String {
        // Remove common currency symbols and whitespace
        let cleaned = input
            .trim()
            .replace("$", "")
            .replace(",", "")
            .replace(" ", "");

        // Handle abbreviations (M, K, B)
        if cleaned.ends_with('M') || cleaned.ends_with('m') {
            if let Ok(base) = cleaned[..cleaned.len() - 1].parse::<f64>() {
                return format!("{:.2}", base * 1_000_000.0);
            }
        } else if cleaned.ends_with('K') || cleaned.ends_with('k') {
            if let Ok(base) = cleaned[..cleaned.len() - 1].parse::<f64>() {
                return format!("{:.2}", base * 1_000.0);
            }
        } else if cleaned.ends_with('B') || cleaned.ends_with('b') {
            if let Ok(base) = cleaned[..cleaned.len() - 1].parse::<f64>() {
                return format!("{:.2}", base * 1_000_000_000.0);
            }
        }

        // Try to parse as decimal
        if let Ok(value) = cleaned.parse::<f64>() {
            format!("{:.2}", value)
        } else {
            cleaned
        }
    }

    /// Parse interest rate to basis points
    /// Handles: "8.75%", "8.75", "875 bps", "875", etc.
    fn parse_interest_rate_to_bps(input: &str) -> Result<i32, AppError> {
        let cleaned = input.trim().to_lowercase();

        // If already in basis points (contains "bps" or "bp")
        if cleaned.contains("bps") || cleaned.contains("bp") {
            let re = Regex::new(r"(\d+(?:\.\d+)?)").unwrap();
            if let Some(cap) = re.captures(&cleaned) {
                let value = cap[1].parse::<f64>().map_err(|_| {
                    AppError::ValidationError(format!("Invalid interest rate: {}", input))
                })?;
                return Ok(value.round() as i32);
            }
        }

        // If percentage (contains "%")
        if cleaned.contains("%") {
            let re = Regex::new(r"(\d+(?:\.\d+)?)").unwrap();
            if let Some(cap) = re.captures(&cleaned) {
                let percent = cap[1].parse::<f64>().map_err(|_| {
                    AppError::ValidationError(format!("Invalid interest rate: {}", input))
                })?;
                return Ok((percent * 100.0).round() as i32);
            }
        }

        // Try to parse as decimal (assume percentage if < 100)
        if let Ok(value) = cleaned.parse::<f64>() {
            if value < 100.0 {
                // Assume percentage
                Ok((value * 100.0).round() as i32)
            } else {
                // Assume already in basis points
                Ok(value.round() as i32)
            }
        } else {
            Err(AppError::ValidationError(format!(
                "Invalid interest rate format: {}",
                input
            )))
        }
    }

    /// Parse date string to DateTime<Utc>
    /// Handles various formats: "2024-01-15", "January 15, 2024", etc.
    fn parse_date(input: &str) -> Result<DateTime<Utc>, AppError> {
        let trimmed = input.trim();

        // Try ISO format first (YYYY-MM-DD)
        if let Ok(dt) = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
            return Ok(DateTime::from_naive_utc_and_offset(
                dt.and_hms_opt(0, 0, 0).unwrap(),
                Utc,
            ));
        }

        // Try M/D/YYYY format
        if let Ok(dt) = chrono::NaiveDate::parse_from_str(trimmed, "%m/%d/%Y") {
            return Ok(DateTime::from_naive_utc_and_offset(
                dt.and_hms_opt(0, 0, 0).unwrap(),
                Utc,
            ));
        }

        // Try D/M/YYYY format
        if let Ok(dt) = chrono::NaiveDate::parse_from_str(trimmed, "%d/%m/%Y") {
            return Ok(DateTime::from_naive_utc_and_offset(
                dt.and_hms_opt(0, 0, 0).unwrap(),
                Utc,
            ));
        }

        // Try "Month D, YYYY" format (e.g., "January 15, 2024")
        if let Ok(dt) = chrono::NaiveDate::parse_from_str(trimmed, "%B %d, %Y") {
            return Ok(DateTime::from_naive_utc_and_offset(
                dt.and_hms_opt(0, 0, 0).unwrap(),
                Utc,
            ));
        }

        // Try RFC3339 (full timestamp)
        if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
            return Ok(dt.with_timezone(&Utc));
        }

        Err(AppError::ValidationError(format!(
            "Invalid date format: {}. Expected formats: YYYY-MM-DD, M/D/YYYY, or 'Month D, YYYY'",
            input
        )))
    }

    /// Parse ratio (LTV, DSCR, etc.) to decimal string
    /// Handles: "0.75", "75%", "75", etc.
    fn parse_ratio(input: &str) -> String {
        let cleaned = input.trim().replace("%", "");

        if let Ok(value) = cleaned.parse::<f64>() {
            if value > 1.0 && value <= 100.0 {
                // Assume percentage, convert to decimal
                format!("{:.4}", value / 100.0)
            } else {
                // Already decimal
                format!("{:.4}", value)
            }
        } else {
            cleaned
        }
    }

    /// Parse decimal value (DSCR, etc.)
    fn parse_decimal(input: &str) -> String {
        let cleaned = input.trim().replace(",", "");

        if let Ok(value) = cleaned.parse::<f64>() {
            format!("{:.4}", value)
        } else {
            cleaned
        }
    }

    /// Normalize deal status to standard values
    fn normalize_deal_status(input: &str) -> String {
        let lower = input.trim().to_lowercase();

        match lower.as_str() {
            "originated" | "origin" | "new" => "originated".to_string(),
            "active" | "current" | "performing" => "active".to_string(),
            "paid_off" | "paid off" | "paid-off" | "paidoff" | "complete" | "completed" => {
                "paid_off".to_string()
            }
            "closed" | "closed out" => "closed".to_string(),
            "defaulted" | "default" | "non-performing" | "nonperforming" => "defaulted".to_string(),
            _ => {
                warn!("Unknown deal status '{}', using as-is", input);
                input.to_string()
            }
        }
    }

    /// Normalize risk level to standard values
    fn normalize_risk_level(input: &str) -> String {
        let lower = input.trim().to_lowercase();

        match lower.as_str() {
            "low" | "l" | "minimal" | "safe" => "low".to_string(),
            "medium" | "med" | "m" | "moderate" | "average" => "medium".to_string(),
            "high" | "h" | "elevated" | "risky" => "high".to_string(),
            _ => {
                warn!("Unknown risk level '{}', using as-is", input);
                input.to_string()
            }
        }
    }

    /// Validate extracted party names for common extraction errors
    ///
    /// Enhanced validation checks for:
    /// - Confidence levels (Low/Ambiguous trigger warnings)
    /// - Party names containing role titles (should be stripped)
    /// - Originator not matching typical financial institution patterns
    /// - Missing borrower name
    /// - Overlapping party names (borrower matching lender would be suspicious)
    /// - Existing extraction warnings from previous processing steps
    ///
    /// Returns a list of validation warnings
    fn validate_party_extraction(extraction: &DealExtractionResult) -> Vec<String> {
        let mut warnings = Vec::new();

        // Propagate existing extraction warnings
        for existing_warning in &extraction.extraction_warnings {
            warnings.push(existing_warning.clone());
        }

        // Check confidence levels and add appropriate warnings
        if extraction.borrower_confidence
            == crate::models::deal_extraction::ConfidenceLevel::Ambiguous
        {
            warnings.push(
                "⚠️  AMBIGUOUS: Multiple borrower candidates found. Extraction requires review."
                    .to_string(),
            );
        } else if extraction.borrower_confidence
            == crate::models::deal_extraction::ConfidenceLevel::Low
        {
            warnings.push("⚠️  LOW CONFIDENCE: Borrower identification uncertain. Manual verification recommended.".to_string());
        }

        if extraction.originator_confidence
            == crate::models::deal_extraction::ConfidenceLevel::Ambiguous
        {
            warnings.push("⚠️  AMBIGUOUS: Multiple originator/lender candidates found. Extraction requires review.".to_string());
        } else if extraction.originator_confidence
            == crate::models::deal_extraction::ConfidenceLevel::Low
        {
            warnings.push("⚠️  LOW CONFIDENCE: Originator identification uncertain. Manual verification recommended.".to_string());
        }

        if extraction.investor_confidence
            == crate::models::deal_extraction::ConfidenceLevel::Ambiguous
        {
            warnings.push("⚠️  AMBIGUOUS: Multiple investor/arranger candidates found. Extraction requires review.".to_string());
        } else if extraction.investor_confidence
            == crate::models::deal_extraction::ConfidenceLevel::Low
        {
            warnings.push("⚠️  LOW CONFIDENCE: Investor identification uncertain. Manual verification recommended.".to_string());
        }

        // Validate borrower name
        if let Some(borrower) = &extraction.borrower_name {
            if borrower.trim().is_empty() {
                warnings.push("Borrower name is empty".to_string());
            }
        } else {
            warnings.push("Borrower name not extracted - this is a required field".to_string());
        }

        // Validate originator (lender/bank)
        if let Some(originator) = &extraction.originator_name {
            let orig_lower = originator.to_lowercase();

            // Expanded list of role titles that should have been stripped
            let role_titles = [
                "as administrative agent",
                "as agent",
                "as facility agent",
                "as collateral agent",
                "as security agent",
                "as issuing lender",
                "as lead lender",
                "as syndication agent",
                ", administrative agent",
                ", agent",
                ", lender",
                "acting as",
                "in its capacity",
                "in capacity of",
            ];

            for title in &role_titles {
                if orig_lower.contains(title) {
                    warnings.push(format!(
                        "⚠️  Originator '{}' contains role title '{}' - should be company name only. Review extraction.",
                        originator, title
                    ));
                    break;
                }
            }

            // Validate originator looks like a financial institution
            let financial_keywords = [
                "bank",
                "trust",
                "capital",
                "financial",
                "credit",
                "lending",
                "securities",
                "asset management",
                "investment",
                "fund",
            ];
            let looks_like_bank = financial_keywords
                .iter()
                .any(|keyword| orig_lower.contains(keyword));

            if !looks_like_bank
                && extraction.originator_confidence
                    != crate::models::deal_extraction::ConfidenceLevel::High
            {
                warnings.push(format!(
                    "⚠️  Originator '{}' doesn't match typical financial institution patterns. Verify this is correct.",
                    originator
                ));
            }
        } else {
            warnings.push("Originator name not extracted - this is a required field".to_string());
        }

        // Validate investor (Lead Arranger/Book Runner)
        if let Some(investor) = &extraction.investor_name {
            let inv_lower = investor.to_lowercase();

            // Expanded list of investor role titles
            let role_titles = [
                "as lead arranger",
                "as sole lead arranger",
                "as arranger",
                "as book runner",
                "as bookrunner",
                "as sole bookrunner",
                "as lead manager",
                ", lead arranger",
                ", arranger",
                ", book runner",
                ", bookrunner",
                "and bookrunner",
                "and lead arranger",
            ];

            for title in &role_titles {
                if inv_lower.contains(title) {
                    warnings.push(format!(
                        "⚠️  Investor '{}' contains role title '{}' - should be company name only. Review extraction.",
                        investor, title
                    ));
                    break;
                }
            }
        }

        // Check for overlapping party names (suspicious pattern)
        if let (Some(borrower), Some(originator)) =
            (&extraction.borrower_name, &extraction.originator_name)
        {
            if borrower.to_lowercase().trim() == originator.to_lowercase().trim() {
                warnings.push(format!(
                    "⚠️  SUSPICIOUS: Borrower and Originator have the same name ('{}'). This is likely an extraction error.",
                    borrower
                ));
            }
        }

        if let (Some(borrower), Some(investor)) =
            (&extraction.borrower_name, &extraction.investor_name)
        {
            if borrower.to_lowercase().trim() == investor.to_lowercase().trim() {
                warnings.push(format!(
                    "⚠️  SUSPICIOUS: Borrower and Investor have the same name ('{}'). This is likely an extraction error.",
                    borrower
                ));
            }
        }

        // Check for generic placeholder names
        let placeholder_patterns = [
            "[",
            "]",
            "company",
            "borrower",
            "lender",
            "example",
            "placeholder",
        ];
        for (party_type, party_name) in [
            ("Borrower", extraction.borrower_name.as_ref()),
            ("Originator", extraction.originator_name.as_ref()),
            ("Investor", extraction.investor_name.as_ref()),
        ] {
            if let Some(name) = party_name {
                let name_lower = name.to_lowercase();
                if placeholder_patterns
                    .iter()
                    .any(|pattern| name_lower.contains(pattern))
                {
                    warnings.push(format!(
                        "⚠️  {} name '{}' appears to be a placeholder or example. Verify extraction.",
                        party_type, name
                    ));
                }
            }
        }

        // Log validation summary
        if warnings.is_empty() {
            debug!("✅ Party extraction validation passed - no issues found");
        } else {
            warn!(
                "Party extraction validation found {} issue(s):",
                warnings.len()
            );
            for warning in &warnings {
                warn!("  - {}", warning);
            }
        }

        warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_currency() {
        assert_eq!(DealTransformer::parse_currency("$1,000,000"), "1000000.00");
        assert_eq!(DealTransformer::parse_currency("1000000.50"), "1000000.50");
        assert_eq!(DealTransformer::parse_currency("1.5M"), "1500000.00");
        assert_eq!(DealTransformer::parse_currency("500K"), "500000.00");
        assert_eq!(DealTransformer::parse_currency("2B"), "2000000000.00");
    }

    #[test]
    fn test_parse_interest_rate() {
        assert_eq!(
            DealTransformer::parse_interest_rate_to_bps("8.75%").unwrap(),
            875
        );
        assert_eq!(
            DealTransformer::parse_interest_rate_to_bps("8.75").unwrap(),
            875
        );
        assert_eq!(
            DealTransformer::parse_interest_rate_to_bps("875 bps").unwrap(),
            875
        );
        assert_eq!(
            DealTransformer::parse_interest_rate_to_bps("875").unwrap(),
            875
        );
    }

    #[test]
    fn test_parse_ratio() {
        assert_eq!(DealTransformer::parse_ratio("0.75"), "0.7500");
        assert_eq!(DealTransformer::parse_ratio("75%"), "0.7500");
        assert_eq!(DealTransformer::parse_ratio("75"), "0.7500");
    }

    #[test]
    fn test_normalize_deal_status() {
        assert_eq!(
            DealTransformer::normalize_deal_status("originated"),
            "originated"
        );
        assert_eq!(DealTransformer::normalize_deal_status("Active"), "active");
        assert_eq!(
            DealTransformer::normalize_deal_status("Paid Off"),
            "paid_off"
        );
        assert_eq!(
            DealTransformer::normalize_deal_status("DEFAULTED"),
            "defaulted"
        );
    }

    #[test]
    fn test_normalize_risk_level() {
        assert_eq!(DealTransformer::normalize_risk_level("low"), "low");
        assert_eq!(DealTransformer::normalize_risk_level("Medium"), "medium");
        assert_eq!(DealTransformer::normalize_risk_level("HIGH"), "high");
    }
}
