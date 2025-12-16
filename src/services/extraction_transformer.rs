use crate::{
    error::AppError,
    models::{document::DocumentType, taxonomy::*},
};
use serde_json::Value;
use tracing::{debug, warn};
use uuid::Uuid;

// Type aliases for cleaner code
type CreditAgreement = CreateCreditAgreementApiRequest;
type FeeLetter = CreateFeeLetterApiRequest;
type SecurityAgreement = CreateSecurityAgreementApiRequest;
type Guaranty = CreateGuarantyApiRequest;
type Assignment = CreateAssignmentAssumptionAgreementApiRequest;
type Participation = CreateParticipationAgreementApiRequest;
type LegalOpinion = CreateLegalOpinionApiRequest;

/// Transform extracted data into document-specific API requests
pub struct ExtractionTransformer;

impl ExtractionTransformer {
    /// Transform raw JSON extraction to the appropriate taxonomy API request
    ///
    /// The extraction JSON has document-type-specific structure configured in NuExtract projects.
    /// For example, credit agreements have a "credit_agreement" key with borrower, lender, etc.
    pub fn transform(
        document_id: &Uuid,
        document_type: DocumentType,
        extraction: &Value,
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

    /// Helper to extract string from JSON
    fn get_string(value: &Value, key: &str) -> Option<String> {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
    }

    /// Helper to extract number from JSON
    fn get_number(value: &Value, key: &str) -> Option<f64> {
        value
            .get(key)
            .and_then(|v| v.as_f64().or_else(|| v.as_i64().map(|i| i as f64)))
    }

    /// Helper to parse currency string to f64
    fn parse_currency(s: &str) -> f64 {
        let cleaned = s
            .replace(['$', ',', ' '], "")
            .replace("million", "000000")
            .replace("billion", "000000000")
            .replace('M', "000000")
            .replace('B', "000000000")
            .replace('K', "000");

        cleaned.parse::<f64>().unwrap_or(0.0)
    }

    /// Transform to Credit Agreement API request
    fn transform_credit_agreement(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming credit agreement extraction to API request");
        debug!(
            "Extraction JSON keys: {:?}",
            extraction.as_object().map(|o| o.keys().collect::<Vec<_>>())
        );

        // Handle both nested (credit_agreement object) and top-level field structures
        let credit_data = extraction.get("credit_agreement").unwrap_or(extraction);
        debug!(
            "Using credit data from: {}",
            if extraction.get("credit_agreement").is_some() {
                "nested credit_agreement"
            } else {
                "top-level"
            }
        );

        // Extract required fields with fallbacks
        let borrower = Self::get_string(credit_data, "borrower")
            .unwrap_or_else(|| "Unknown Borrower".to_string());
        debug!("Extracted borrower: {}", borrower);

        let lender = Self::get_string(credit_data, "lender")
            .or_else(|| Self::get_string(credit_data, "originator"))
            .unwrap_or_else(|| "Unknown Lender".to_string());

        // Parse facility amount
        let facility_amount = if let Some(amount) = Self::get_number(credit_data, "facility_amount")
        {
            amount
        } else if let Some(amount_str) = Self::get_string(credit_data, "facility_amount") {
            Self::parse_currency(&amount_str)
        } else {
            0.0
        };

        // Get current date as fallback
        let current_date = chrono::Utc::now().format("%Y-%m-%d").to_string();

        let maturity_date =
            Self::get_string(credit_data, "maturity_date").unwrap_or_else(|| current_date.clone());

        let effective_date = Self::get_string(credit_data, "effective_date")
            .or_else(|| Self::get_string(credit_data, "acceptance_date")) // Also try acceptance_date
            .or_else(|| Self::get_string(credit_data, "closing_date"))
            .unwrap_or_else(|| current_date.clone());

        // Extract governing law
        let governing_law = Self::get_string(credit_data, "governing_law")
            .or_else(|| {
                // Try array format
                credit_data
                    .get("governing_law")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .filter(|law| !law.is_empty() && law.to_lowercase() != "unknown")
            .unwrap_or_else(|| {
                warn!("Governing law not extracted, defaulting to 'New York'");
                "New York".to_string()
            });

        // Extract interest rate
        let (reference_rate, margin_bps) =
            if let Some(interest_rate) = credit_data.get("interest_rate") {
                let standard = Self::get_string(interest_rate, "standard")
                    .unwrap_or_else(|| "SOFR".to_string());
                let percentage = Self::get_number(interest_rate, "percentage").unwrap_or(0.0);
                let margin_bps = (percentage * 100.0) as i32; // Convert to basis points
                (standard, margin_bps)
            } else {
                ("SOFR".to_string(), 0)
            };

        // Extract facility type (default to Term Loan)
        let facility_type = Self::get_string(credit_data, "facility_type")
            .unwrap_or_else(|| "Term Loan".to_string());

        // Check for covenants
        let has_covenants = credit_data
            .get("covenants")
            .and_then(|v| v.as_array())
            .map(|arr| !arr.is_empty())
            .unwrap_or(false);

        // Build Credit Agreement document
        let credit_agreement_doc = CreditAgreement {
            document_id: document_id.to_string(),
            executed_pdf_hash: document_hash.unwrap_or_else(|| "unknown".to_string()),
            borrower_legal_name: borrower,
            agent_or_lender: lender,
            committed_amount: facility_amount.to_string(),
            facility_type,
            maturity_date,
            effective_date: effective_date.clone(),
            closing_date: effective_date,
            reference_rate,
            margin_bps,
            governing_law,
            guarantors_present: false, // Can't determine from new schema
            secured_flag: false,       // Can't determine from new schema
            repayment_type: "Term".to_string(), // Default
            additional_fields: Some(serde_json::json!({
                "has_covenants": has_covenants
            })),
        };

        Ok(TaxonomyDocument::CreditAgreement(credit_agreement_doc))
    }

    /// Transform to Fee Letter API request
    fn transform_fee_letter(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming fee letter extraction to API request");

        // Fee letters use minimal API - just doc_hash and additional_fields
        let fee_letter_doc = FeeLetter {
            document_id: document_id.to_string(),
            doc_hash_fee_letter: document_hash.unwrap_or_else(|| "unknown".to_string()),
            additional_fields: Some(extraction.clone()),
        };

        Ok(TaxonomyDocument::FeeLetter(fee_letter_doc))
    }

    /// Transform to Security Agreement API request
    fn transform_security_agreement(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming security agreement extraction to API request");

        // Extract required fields from collateral_package
        let collateral_package = extraction.get("collateral_package");

        let grantor = if let Some(pkg) = collateral_package {
            Self::get_string(pkg, "grantor_name").unwrap_or_else(|| "Unknown Grantor".to_string())
        } else {
            "Unknown Grantor".to_string()
        };

        let secured_party = if let Some(pkg) = collateral_package {
            Self::get_string(pkg, "secured_party_name")
                .unwrap_or_else(|| "Unknown Secured Party".to_string())
        } else {
            "Unknown Secured Party".to_string()
        };

        let governing_law = if let Some(pkg) = collateral_package {
            Self::get_string(pkg, "governing_law_jurisdiction")
                .unwrap_or_else(|| "New York".to_string())
        } else {
            "New York".to_string()
        };

        let effective_date = if let Some(pkg) = collateral_package {
            Self::get_string(pkg, "agreement_date")
                .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string())
        } else {
            chrono::Utc::now().format("%Y-%m-%d").to_string()
        };

        let security_agreement_doc = SecurityAgreement {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| "unknown".to_string()),
            grantor,
            secured_party,
            collateral_scope_summary: "See additional_fields for full collateral details"
                .to_string(),
            perfection_methods: vec!["UCC Filing".to_string()],
            governing_law,
            effective_date,
            additional_fields: Some(extraction.clone()),
        };

        Ok(TaxonomyDocument::SecurityAgreement(security_agreement_doc))
    }

    /// Transform to Guaranty API request
    fn transform_guaranty(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming guaranty extraction to API request");

        let guarantor_name = Self::get_string(extraction, "guarantor_legal_name")
            .unwrap_or_else(|| "Unknown Guarantor".to_string());

        let coverage_scope =
            Self::get_string(extraction, "coverage_scope").unwrap_or_else(|| "Full".to_string());

        let governing_law =
            Self::get_string(extraction, "governing_law").unwrap_or_else(|| "New York".to_string());

        let effective_date = Self::get_string(extraction, "effective_date")
            .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string());

        let guaranty_doc = Guaranty {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| "unknown".to_string()),
            guarantor_name,
            beneficiary: "See additional_fields".to_string(),
            guarantee_type: Self::get_string(extraction, "recourse_type")
                .unwrap_or_else(|| "Full Recourse".to_string()),
            coverage_scope,
            effective_date,
            governing_law,
            additional_fields: Some(extraction.clone()),
        };

        Ok(TaxonomyDocument::Guaranty(guaranty_doc))
    }

    /// Transform to Assignment API request
    fn transform_assignment(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming assignment extraction to API request");

        // Assignment uses minimal API
        let assignment_doc = Assignment {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| "unknown".to_string()),
            additional_fields: Some(extraction.clone()),
        };

        Ok(TaxonomyDocument::AssignmentAssumptionAgreement(
            assignment_doc,
        ))
    }

    /// Transform to Participation API request
    fn transform_participation(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming participation extraction to API request");

        // Participation uses minimal API
        let participation_doc = Participation {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| "unknown".to_string()),
            additional_fields: Some(extraction.clone()),
        };

        Ok(TaxonomyDocument::ParticipationAgreement(participation_doc))
    }

    /// Transform to Legal Opinion API request
    fn transform_legal_opinion(
        document_id: &Uuid,
        extraction: &Value,
        document_hash: Option<String>,
    ) -> Result<TaxonomyDocument, AppError> {
        debug!("Transforming legal opinion extraction to API request");

        // Legal Opinion uses minimal API
        let legal_opinion_doc = LegalOpinion {
            document_id: document_id.to_string(),
            doc_hash: document_hash.unwrap_or_else(|| "unknown".to_string()),
            additional_fields: Some(extraction.clone()),
        };

        Ok(TaxonomyDocument::LegalOpinion(legal_opinion_doc))
    }
}
