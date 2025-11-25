use crate::{
    error::AppError,
    models::{
        document_types::DocumentType,
        extraction::GeneralExtractionSchema,
        taxonomy::*,
    },
};
use tracing::{debug, warn};
use uuid::Uuid;

/// Transform extracted data into document-specific API requests
pub struct ExtractionTransformer;

impl ExtractionTransformer {
    /// Transform GeneralExtractionSchema to the appropriate taxonomy API request
    pub fn transform(
        document_id: &Uuid,
        document_type: DocumentType,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        match document_type {
            DocumentType::CreditAgreement => {
                Self::transform_credit_agreement(document_id, extraction, document_hash)
            }
            DocumentType::FeeLetter => {
                Self::transform_fee_letter(document_id, extraction, document_hash)
            }
            DocumentType::SecurityAgreement => {
                Self::transform_security_agreement(document_id, extraction, document_hash)
            }
            DocumentType::Guaranty => {
                Self::transform_guaranty(document_id, extraction, document_hash)
            }
            DocumentType::Assignment => {
                Self::transform_assignment(document_id, extraction, document_hash)
            }
            DocumentType::Participation => {
                Self::transform_participation(document_id, extraction, document_hash)
            }
            DocumentType::LegalOpinion => {
                Self::transform_legal_opinion(document_id, extraction, document_hash)
            }
            DocumentType::Generic => {
                warn!("Cannot transform generic document type to taxonomy API request");
                Err(AppError::ValidationError(
                    "Generic document type cannot be inserted into taxonomy".to_string(),
                ))
            }
        }
    }

    /// Helper to find a party by role
    fn find_party_by_role(extraction: &GeneralExtractionSchema, role: &str) -> Option<String> {
        extraction
            .parties
            .iter()
            .find(|p| {
                p.role
                    .as_ref()
                    .map(|r| r.to_lowercase().contains(&role.to_lowercase()))
                    .unwrap_or(false)
            })
            .and_then(|p| p.name.clone())
    }

    /// Helper to find a financial term by type
    fn find_financial_term(extraction: &GeneralExtractionSchema, term_type: &str) -> Option<String> {
        extraction
            .financial_terms
            .iter()
            .find(|t| {
                t.term_type
                    .as_ref()
                    .map(|tt| tt.to_lowercase().contains(&term_type.to_lowercase()))
                    .unwrap_or(false)
            })
            .and_then(|t| t.value.clone())
    }

    /// Helper to find a date by type
    fn find_date(extraction: &GeneralExtractionSchema, date_type: &str) -> Option<String> {
        extraction
            .dates
            .iter()
            .find(|d| {
                d.date_type
                    .as_ref()
                    .map(|dt| dt.to_lowercase().contains(&date_type.to_lowercase()))
                    .unwrap_or(false)
            })
            .and_then(|d| d.date.clone())
    }

    /// Transform to Credit Agreement API request
    fn transform_credit_agreement(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming credit agreement extraction to API request");

        // Extract required fields with fallbacks
        let borrower = Self::find_party_by_role(extraction, "borrower")
            .unwrap_or_else(|| "Unknown Borrower".to_string());

        let agent_or_lender = Self::find_party_by_role(extraction, "agent")
            .or_else(|| Self::find_party_by_role(extraction, "lender"))
            .unwrap_or_else(|| "Unknown Lender".to_string());

        let facility_amount_raw = Self::find_financial_term(extraction, "facility")
            .or_else(|| Self::find_financial_term(extraction, "amount"))
            .unwrap_or_else(|| "0".to_string());

        // Parse and clean the amount (remove commas, $, convert M/K/B)
        let facility_amount = Self::parse_currency(&facility_amount_raw);

        // Get current date as fallback for missing dates
        let current_date = chrono::Utc::now().format("%Y-%m-%d").to_string();

        let maturity_date = Self::find_date(extraction, "maturity")
            .unwrap_or_else(|| current_date.clone());

        let effective_date = Self::find_date(extraction, "effective")
            .or_else(|| Self::find_date(extraction, "agreement"))
            .or_else(|| Self::find_date(extraction, "closing"))
            .unwrap_or_else(|| current_date.clone());

        let closing_date = Self::find_date(extraction, "closing")
            .or_else(|| Self::find_date(extraction, "effective"))
            .unwrap_or_else(|| current_date.clone());

        let governing_law = extraction
            .document_info
            .governing_law
            .clone()
            .filter(|law| !law.is_empty() && law.to_lowercase() != "unknown")
            .unwrap_or_else(|| {
                // Default to New York (most common for US credit agreements)
                warn!("Governing law not extracted or invalid, defaulting to 'New York'");
                "New York".to_string()
            });

        // Extract margin/spread from financial terms
        let margin_str = Self::find_financial_term(extraction, "margin")
            .or_else(|| Self::find_financial_term(extraction, "spread"))
            .unwrap_or_else(|| "0".to_string());

        // Parse margin as basis points (try to extract numeric value)
        let margin_bps = margin_str
            .chars()
            .filter(|c| c.is_numeric() || *c == '.' || *c == '-')
            .collect::<String>()
            .parse::<f64>()
            .unwrap_or(0.0) as i32;

        // Determine reference rate
        let reference_rate = Self::find_financial_term(extraction, "rate")
            .or_else(|| Self::find_financial_term(extraction, "interest"))
            .filter(|rate| !rate.is_empty() && rate.to_lowercase() != "unknown")
            .unwrap_or_else(|| {
                // Try to detect common reference rates in text
                if let Some(ref v) = extraction.additional_fields.as_object() {
                    for value in v.values() {
                        if let Some(s) = value.as_str() {
                            let s_lower = s.to_lowercase();
                            if s_lower.contains("sofr") {
                                return "SOFR".to_string();
                            } else if s_lower.contains("libor") {
                                return "LIBOR".to_string();
                            } else if s_lower.contains("prime") {
                                return "Prime".to_string();
                            }
                        }
                    }
                }
                // Default to SOFR (most common modern reference rate)
                warn!("Reference rate not extracted or invalid, defaulting to 'SOFR'");
                "SOFR".to_string()
            });

        // Determine facility type
        let facility_type = Self::find_financial_term(extraction, "facility_type")
            .or_else(|| Self::find_financial_term(extraction, "type"))
            .unwrap_or_else(|| {
                // Try to detect from text
                if let Some(summary) = &extraction.document_info.summary {
                    let s = summary.to_lowercase();
                    if s.contains("term loan") {
                        return "Term Loan".to_string();
                    } else if s.contains("revolver") || s.contains("revolving") {
                        return "Revolver".to_string();
                    }
                }
                "Term Loan".to_string() // Default
            });

        // Check for guarantors
        let guarantors_present = extraction
            .parties
            .iter()
            .any(|p| {
                p.role
                    .as_ref()
                    .map(|r| r.to_lowercase().contains("guarantor"))
                    .unwrap_or(false)
            });

        // Check if secured (look for collateral mentions)
        let secured_flag = extraction
            .responsibilities
            .iter()
            .any(|r| {
                r.description
                    .as_ref()
                    .map(|d| {
                        let d = d.to_lowercase();
                        d.contains("collateral") || d.contains("security") || d.contains("pledge")
                    })
                    .unwrap_or(false)
            })
            || extraction
                .document_info
                .summary
                .as_ref()
                .map(|s| {
                    let s = s.to_lowercase();
                    s.contains("secured") || s.contains("collateral")
                })
                .unwrap_or(false);

        let request = CreateCreditAgreementApiRequest {
            document_id: document_id.to_string(),
            executed_pdf_hash: document_hash.unwrap_or_else(|| document_id.to_string()),
            effective_date,
            maturity_date,
            closing_date,
            governing_law,
            borrower_legal_name: borrower,
            agent_or_lender,
            guarantors_present,
            facility_type,
            committed_amount: facility_amount,
            repayment_type: "Amortizing".to_string(), // Default, could be extracted
            reference_rate,
            margin_bps,
            secured_flag,
            additional_fields: Some(extraction.additional_fields.clone()),
        };

        Ok(TaxonomyDocument::CreditAgreement(request))
    }

    /// Transform to Fee Letter API request
    fn transform_fee_letter(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming fee letter extraction to API request");

        // Extract dates
        let effective_date = Self::find_date(extraction, "effective")
            .or_else(|| Self::find_date(extraction, "agreement"));

        let expiry_date = Self::find_date(extraction, "expiry")
            .or_else(|| Self::find_date(extraction, "maturity"));

        // Extract parties
        let payer_parties: Vec<String> = extraction
            .parties
            .iter()
            .filter(|p| {
                p.role
                    .as_ref()
                    .map(|r| {
                        let r_lower = r.to_lowercase();
                        r_lower.contains("borrower") || r_lower.contains("payer")
                    })
                    .unwrap_or(false)
            })
            .filter_map(|p| p.name.clone())
            .collect();

        let payee_parties: Vec<String> = extraction
            .parties
            .iter()
            .filter(|p| {
                p.role
                    .as_ref()
                    .map(|r| {
                        let r_lower = r.to_lowercase();
                        r_lower.contains("lender")
                            || r_lower.contains("agent")
                            || r_lower.contains("payee")
                            || r_lower.contains("bank")
                    })
                    .unwrap_or(false)
            })
            .filter_map(|p| p.name.clone())
            .collect();

        // Extract financial terms and build fee_components
        let mut fee_components = serde_json::Map::new();
        let mut upfront_fee_pct: Option<f64> = None;
        let mut unused_commitment_fee_bps: Option<i32> = None;
        let mut amendment_fee_amount: Option<String> = None;
        let mut agency_fee_amount: Option<String> = None;

        for term in &extraction.financial_terms {
            if let Some(ref term_type) = term.term_type {
                let term_type_lower = term_type.to_lowercase();

                // Store in fee_components
                if let Some(ref value) = term.value {
                    fee_components.insert(
                        term_type.clone(),
                        serde_json::json!({
                            "value": value,
                            "description": term.description.clone()
                        })
                    );

                    // Parse specific fee types
                    if term_type_lower.contains("upfront") {
                        // Try to extract percentage
                        if let Some(pct) = Self::extract_percentage(value) {
                            upfront_fee_pct = Some(pct);
                        }
                    } else if term_type_lower.contains("unused") || term_type_lower.contains("commitment") {
                        // Try to extract basis points
                        if let Some(bps) = Self::extract_basis_points(value) {
                            unused_commitment_fee_bps = Some(bps);
                        }
                    } else if term_type_lower.contains("amendment") {
                        amendment_fee_amount = Some(value.clone());
                    } else if term_type_lower.contains("agency") || term_type_lower.contains("administrative") {
                        agency_fee_amount = Some(value.clone());
                    }
                } else if term.description.is_some() {
                    // If no value but has description, store description
                    fee_components.insert(
                        term_type.clone(),
                        serde_json::json!({
                            "description": term.description.clone()
                        })
                    );
                }
            }
        }

        // Build additional_fields with API-expected structure
        let mut additional_fields = serde_json::Map::new();

        if let Some(date) = effective_date {
            additional_fields.insert("effective_date".to_string(), serde_json::json!(date));
        }
        if let Some(date) = expiry_date {
            additional_fields.insert("expiry_date".to_string(), serde_json::json!(date));
        }
        if !payer_parties.is_empty() {
            additional_fields.insert("payer_party".to_string(), serde_json::json!(payer_parties));
        }
        if !payee_parties.is_empty() {
            additional_fields.insert("payee_party".to_string(), serde_json::json!(payee_parties));
        }
        if !fee_components.is_empty() {
            additional_fields.insert("fee_components".to_string(), serde_json::json!(fee_components));
        }
        if let Some(pct) = upfront_fee_pct {
            additional_fields.insert("upfront_fee_pct".to_string(), serde_json::json!(pct));
        }
        if let Some(bps) = unused_commitment_fee_bps {
            additional_fields.insert("unused_commitment_fee_bps".to_string(), serde_json::json!(bps));
        }
        if let Some(amt) = amendment_fee_amount {
            additional_fields.insert("amendment_fee_amount".to_string(), serde_json::json!(amt));
        }
        if let Some(amt) = agency_fee_amount {
            additional_fields.insert("agency_fee_amount".to_string(), serde_json::json!(amt));
        }

        // Add governing law if present
        if let Some(ref law) = extraction.document_info.governing_law {
            additional_fields.insert("governing_law".to_string(), serde_json::json!(law));
        }

        // Include original additional_fields
        if let Some(obj) = extraction.additional_fields.as_object() {
            for (k, v) in obj {
                additional_fields.entry(k.clone()).or_insert(v.clone());
            }
        }

        let request = CreateFeeLetterApiRequest {
            document_id: document_id.to_string(),
            doc_hash_fee_letter: document_hash.unwrap_or_else(|| document_id.to_string()),
            additional_fields: Some(serde_json::Value::Object(additional_fields)),
        };

        Ok(TaxonomyDocument::FeeLetter(request))
    }

    /// Helper to extract percentage from a string (e.g., "0.50%" -> 0.5)
    fn extract_percentage(value: &str) -> Option<f64> {
        let numeric_str: String = value
            .chars()
            .filter(|c| c.is_numeric() || *c == '.')
            .collect();

        numeric_str.parse::<f64>().ok()
    }

    /// Helper to extract basis points from a string (e.g., "350 bps" -> 350)
    fn extract_basis_points(value: &str) -> Option<i32> {
        let numeric_str: String = value
            .chars()
            .filter(|c| c.is_numeric())
            .collect();

        numeric_str.parse::<i32>().ok()
    }

    /// Transform to Security Agreement API request
    fn transform_security_agreement(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming security agreement extraction to API request");

        let grantor = Self::find_party_by_role(extraction, "grantor")
            .or_else(|| Self::find_party_by_role(extraction, "borrower"))
            .unwrap_or_else(|| "Unknown Grantor".to_string());

        let secured_party = Self::find_party_by_role(extraction, "secured party")
            .or_else(|| Self::find_party_by_role(extraction, "lender"))
            .unwrap_or_else(|| "Unknown Secured Party".to_string());

        let current_date = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let effective_date = Self::find_date(extraction, "effective")
            .or_else(|| Self::find_date(extraction, "agreement"))
            .unwrap_or_else(|| current_date);

        let governing_law = extraction
            .document_info
            .governing_law
            .clone()
            .filter(|law| !law.is_empty() && law.to_lowercase() != "unknown")
            .unwrap_or_else(|| {
                // Default to New York (most common for US credit agreements)
                warn!("Governing law not extracted or invalid, defaulting to 'New York'");
                "New York".to_string()
            });

        // Extract collateral description from summary or responsibilities
        let collateral_scope = extraction
            .document_info
            .summary
            .clone()
            .or_else(|| {
                extraction
                    .responsibilities
                    .first()
                    .and_then(|r| r.description.clone())
            })
            .unwrap_or_else(|| "All assets".to_string());

        // Default perfection methods
        let perfection_methods = vec!["UCC-1 Filing".to_string()];

        let request = CreateSecurityAgreementApiRequest {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| document_id.to_string()),
            grantor,
            secured_party,
            collateral_scope_summary: collateral_scope,
            perfection_methods,
            governing_law,
            effective_date,
            additional_fields: Some(extraction.additional_fields.clone()),
        };

        Ok(TaxonomyDocument::SecurityAgreement(request))
    }

    /// Transform to Guaranty API request
    fn transform_guaranty(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming guaranty extraction to API request");

        let guarantor = Self::find_party_by_role(extraction, "guarantor")
            .unwrap_or_else(|| "Unknown Guarantor".to_string());

        let beneficiary = Self::find_party_by_role(extraction, "beneficiary")
            .or_else(|| Self::find_party_by_role(extraction, "lender"))
            .unwrap_or_else(|| "Unknown Beneficiary".to_string());

        let current_date = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let effective_date = Self::find_date(extraction, "effective")
            .or_else(|| Self::find_date(extraction, "agreement"))
            .unwrap_or_else(|| current_date);

        let governing_law = extraction
            .document_info
            .governing_law
            .clone()
            .filter(|law| !law.is_empty() && law.to_lowercase() != "unknown")
            .unwrap_or_else(|| {
                // Default to New York (most common for US credit agreements)
                warn!("Governing law not extracted or invalid, defaulting to 'New York'");
                "New York".to_string()
            });

        // Determine guarantee type and coverage
        let guarantee_type = "Unlimited".to_string(); // Default
        let coverage_scope = "All obligations".to_string(); // Default

        let request = CreateGuarantyApiRequest {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| document_id.to_string()),
            guarantor_name: guarantor,
            beneficiary,
            guarantee_type,
            coverage_scope,
            effective_date,
            governing_law,
            additional_fields: Some(extraction.additional_fields.clone()),
        };

        Ok(TaxonomyDocument::Guaranty(request))
    }

    /// Transform to Assignment API request
    fn transform_assignment(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming assignment extraction to API request");

        let request = CreateAssignmentAssumptionAgreementApiRequest {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| document_id.to_string()),
            additional_fields: Some(extraction.additional_fields.clone()),
        };

        Ok(TaxonomyDocument::AssignmentAssumptionAgreement(request))
    }

    /// Transform to Participation API request
    fn transform_participation(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming participation extraction to API request");

        let request = CreateParticipationAgreementApiRequest {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| document_id.to_string()),
            additional_fields: Some(extraction.additional_fields.clone()),
        };

        Ok(TaxonomyDocument::ParticipationAgreement(request))
    }

    /// Transform to Legal Opinion API request
    fn transform_legal_opinion(
        document_id: &Uuid,
        extraction: &GeneralExtractionSchema,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming legal opinion extraction to API request");

        let request = CreateLegalOpinionApiRequest {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| document_id.to_string()),
            additional_fields: Some(extraction.additional_fields.clone()),
        };

        Ok(TaxonomyDocument::LegalOpinion(request))
    }

    /// Parse currency string to normalized decimal format
    /// Handles: "$125,000,000", "125000000.00", "125M", etc.
    /// Returns string without commas, symbols, or abbreviations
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::extraction::*;

    #[test]
    fn test_transform_credit_agreement() {
        let document_id = Uuid::new_v4();
        let extraction = GeneralExtractionSchema {
            document_info: DocumentInfo {
                document_type: Some("Credit Agreement".to_string()),
                title: Some("Test Credit Agreement".to_string()),
                summary: Some("Term loan facility".to_string()),
                governing_law: Some("New York".to_string()),
            },
            covenants: vec![], // Add empty covenants vector
            parties: vec![
                Party {
                    role: Some("Borrower".to_string()),
                    name: Some("ABC Corp".to_string()),
                    description: None,
                },
                Party {
                    role: Some("Agent".to_string()),
                    name: Some("Bank of America".to_string()),
                    description: None,
                },
            ],
            financial_terms: vec![
                FinancialTerm {
                    term_type: Some("Facility Amount".to_string()),
                    value: Some("$50,000,000".to_string()),
                    description: None,
                },
                FinancialTerm {
                    term_type: Some("Margin".to_string()),
                    value: Some("350 bps".to_string()),
                    description: None,
                },
            ],
            dates: vec![
                DateInfo {
                    date_type: Some("Maturity Date".to_string()),
                    date: Some("2028-12-31".to_string()),
                    description: None,
                },
                DateInfo {
                    date_type: Some("Effective Date".to_string()),
                    date: Some("2023-01-01".to_string()),
                    description: None,
                },
            ],
            responsibilities: vec![],
            additional_fields: serde_json::json!({}),
        };

        let result = ExtractionTransformer::transform_credit_agreement(
            &document_id,
            &extraction,
            Some("hash123".to_string()),
        );

        assert!(result.is_ok());
        if let Ok(TaxonomyDocument::CreditAgreement(req)) = result {
            assert_eq!(req.borrower_legal_name, "ABC Corp");
            assert_eq!(req.agent_or_lender, "Bank of America");
            assert_eq!(req.maturity_date, "2028-12-31");
            assert_eq!(req.margin_bps, 350);
        } else {
            panic!("Expected CreditAgreement variant");
        }
    }
}
