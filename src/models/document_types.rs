use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::str::FromStr;

use crate::models::covenant::Covenant;

/// Document type classification for ARDA taxonomy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    /// Core loan agreement
    CreditAgreement,
    /// Fee schedule and payment terms
    FeeLetter,
    /// Collateral security interests
    SecurityAgreement,
    /// Obligation guarantees
    Guaranty,
    /// Loan position transfers
    Assignment,
    /// Economic interest sharing
    Participation,
    /// Legal enforceability opinion
    LegalOpinion,
    /// Fallback for unknown types
    Generic,
}

impl DocumentType {
    /// Convert from string representation (supports both snake_case and human-readable formats)
    pub fn parse_flexible(s: &str) -> Option<Self> {
        let normalized = s.to_lowercase().replace(" ", "_");
        match normalized.as_str() {
            "credit_agreement" | "creditagreement" | "loan_agreement" => {
                Some(Self::CreditAgreement)
            }
            "fee_letter" | "feeletter" => Some(Self::FeeLetter),
            "security_agreement" | "securityagreement" => Some(Self::SecurityAgreement),
            "guaranty" => Some(Self::Guaranty),
            "assignment" | "assignment_agreement" | "assignment_&_assumption_agreement" => {
                Some(Self::Assignment)
            }
            "participation" | "participation_agreement" => Some(Self::Participation),
            "legal_opinion" | "legalopinion" => Some(Self::LegalOpinion),
            "generic" | "" => Some(Self::Generic),
            // Handle common variations
            "amendment" | "letter_agreement" => Some(Self::Generic),
            _ => None,
        }
    }

    /// Get string representation
    #[allow(dead_code)]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::CreditAgreement => "credit_agreement",
            Self::FeeLetter => "fee_letter",
            Self::SecurityAgreement => "security_agreement",
            Self::Guaranty => "guaranty",
            Self::Assignment => "assignment",
            Self::Participation => "participation",
            Self::LegalOpinion => "legal_opinion",
            Self::Generic => "generic",
        }
    }
}

impl FromStr for DocumentType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "credit_agreement" => Ok(Self::CreditAgreement),
            "fee_letter" => Ok(Self::FeeLetter),
            "security_agreement" => Ok(Self::SecurityAgreement),
            "guaranty" => Ok(Self::Guaranty),
            "assignment" => Ok(Self::Assignment),
            "participation" => Ok(Self::Participation),
            "legal_opinion" => Ok(Self::LegalOpinion),
            "generic" => Ok(Self::Generic),
            _ => Err(format!("Unknown document type: {}", s)),
        }
    }
}

/// Common escalation structure for all document types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct Escalation {
    /// Type of issue (e.g., "missing_field", "invalid_enum", "validation_error")
    #[serde(rename = "type")]
    pub escalation_type: String,

    /// Human-readable message describing the issue
    pub message: String,

    /// Where to route for resolution (e.g., "human_review", "automated_fix")
    pub route_to: String,
}

/// Common fields present in all document schemas
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct CommonFields {
    /// Document type identifier
    pub doc_type: String,

    /// References to related documents (IDs or hashes)
    #[serde(default)]
    pub linked_documents: Vec<String>,

    /// Issues requiring attention or review
    #[serde(default)]
    pub escalations: Vec<Escalation>,
}

// ============================================================================
// Credit Agreement Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct CreditAgreementSchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Document identifier
    pub document_id: Option<String>,

    /// Hash of the credit agreement document
    pub doc_hash_credit_agreement: Option<String>,

    /// Total facility amount
    pub facility_amount: Option<Value>,

    /// Interest rate (can be percentage or reference rate)
    pub interest_rate: Option<String>,

    /// Currency of the facility
    pub currency: Option<String>,

    /// Loan maturity date
    pub maturity_date: Option<String>,

    /// Financial and operational covenants
    /// Array of structured covenant objects covering all 6 categories:
    /// Financial, Reporting, Affirmative, Negative, Operational, Consent
    pub covenants: Option<Vec<Covenant>>,

    /// Events that trigger default
    pub events_of_default: Vec<String>,

    /// Governing law jurisdiction
    pub governing_law: Option<String>,

    /// Amendment procedures
    pub amendment_mechanics: Option<String>,
}

// ============================================================================
// Fee Letter Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct FeeLetterSchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Document identifier
    pub document_id: Option<String>,

    /// Hash of the fee letter document
    pub doc_hash_fee_letter: Option<String>,

    /// Types of fees (upfront, unused, arranger, OID, commitment, administrative)
    pub fee_type: Vec<String>,

    /// Fee amounts for each fee type
    pub fee_amount: Option<Value>,

    /// Currency for fee payments
    pub currency: Option<String>,

    /// When fees are due
    pub payment_timing: Option<String>,

    /// Parties paying the fees
    pub payer_party: Vec<String>,

    /// Parties receiving the fees
    pub payee_party: Vec<String>,

    /// Effective date of fee letter
    pub effective_date: Option<String>,

    /// Whether terms are confidential
    pub confidentiality_flag: Option<bool>,

    /// Governing law jurisdiction
    pub governing_law: Option<String>,

    /// Reference to amendments
    pub amendment_reference: Option<String>,

    /// Signature information
    pub signature_block: Option<Value>,
}

// ============================================================================
// Security Agreement Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct SecurityAgreementSchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Document identifier
    pub document_id: Option<String>,

    /// Hash of the security agreement
    pub doc_hash_security_agreement: Option<String>,

    /// Name of the party granting security
    pub grantor_name: Option<String>,

    /// Name of the secured party
    pub secured_party_name: Option<String>,

    /// Description of collateral covered
    pub collateral_scope: Option<String>,

    /// Collateral specifically excluded
    pub collateral_exclusions: Option<String>,

    /// Method of perfecting security interest
    pub perfection_method: Option<String>,

    /// Jurisdiction where perfection occurs
    pub jurisdiction_of_perfection: Option<String>,

    /// Whether collateral secures multiple obligations
    pub cross_collateralization_flag: Option<bool>,

    /// Description of obligations secured
    pub obligations_secured: Option<String>,

    /// Rights upon default
    pub enforcement_rights: Option<String>,

    /// Conditions for releasing collateral
    pub release_conditions: Option<String>,

    /// Governing law jurisdiction
    pub governing_law: Option<String>,

    /// Whether UCC filing is required
    pub ucc_filing_flag: Option<bool>,

    /// List of attached exhibits
    pub attached_exhibits: Vec<String>,
}

// ============================================================================
// Guaranty Agreement Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct GuarantySchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Document identifier
    pub document_id: Option<String>,

    /// Hash of the guaranty document
    pub doc_hash_guaranty: Option<String>,

    /// Legal name of guarantor
    pub guarantor_legal_name: Option<String>,

    /// Type of recourse (payment, collection, limited)
    pub recourse_type: Option<String>,

    /// Scope of coverage (all_obligations, capped, specific_only, carveout)
    pub coverage_scope: Option<String>,

    /// Maximum liability cap (if applicable)
    pub liability_cap: Option<Value>,

    /// Conditions for termination
    pub termination_clause: Option<bool>,

    /// Whether subrogation rights are waived
    pub subrogation_waiver: Option<bool>,

    /// Governing law jurisdiction
    pub governing_law: Option<String>,

    /// Whether financial reporting is required
    pub financial_reporting_flag: Option<bool>,

    /// Whether intercompany debt is subordinated
    pub subordinated_intercompany_debt_flag: Option<bool>,

    /// Events triggering guaranty default
    pub events_of_default: Vec<String>,
}

// ============================================================================
// Assignment Agreement Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct AssignmentSchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Unique assignment identifier
    pub assignment_id: Option<String>,

    /// Hash of the assignment document
    pub doc_hash_assignment: Option<String>,

    /// Effective date of assignment
    pub effective_date: Option<String>,

    /// Name of assignor (selling lender)
    pub assignor_name: Option<String>,

    /// Name of assignee (buying lender)
    pub assignee_name: Option<String>,

    /// Borrower name
    pub borrower_name: Option<String>,

    /// Administrative agent name
    pub administrative_agent: Option<String>,

    /// Reference to underlying credit agreement
    pub credit_agreement_reference: Option<String>,

    /// Commitment amount being assigned
    pub assigned_commitment_amount: Option<Value>,

    /// Outstanding loan amount being assigned
    pub assigned_outstanding_amount: Option<Value>,

    /// Purchase price for the assignment
    pub purchase_price: Option<Value>,

    /// Whether agent consent is required
    pub agent_consent_required: Option<bool>,

    /// Whether borrower consent is required
    pub borrower_consent_required: Option<bool>,

    /// Whether register has been updated
    pub register_update_ack: Option<bool>,

    /// Governing law jurisdiction
    pub governing_law: Option<String>,

    /// Signature information
    pub signature_blocks: Option<Value>,
}

// ============================================================================
// Participation Agreement Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct ParticipationSchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Unique participation identifier
    pub participation_id: Option<String>,

    /// Hash of the participation document
    pub doc_hash_participation: Option<String>,

    /// Effective date of participation
    pub effective_date: Option<String>,

    /// Name of grantor (originating lender)
    pub grantor_name: Option<String>,

    /// Name of participant
    pub participant_name: Option<String>,

    /// Reference to underlying credit agreement
    pub credit_agreement_reference: Option<String>,

    /// Percentage of loan participation
    pub participation_percentage: Option<Value>,

    /// Dollar amount of participation
    pub participation_amount: Option<Value>,

    /// Governing law jurisdiction
    pub governing_law: Option<String>,

    /// Whether participant has voting rights
    pub voting_rights_clause: Option<bool>,

    /// Whether payments are held in trust
    pub payment_trust_clause: Option<bool>,

    /// Whether participant gets default notifications
    pub default_notification_clause: Option<bool>,

    /// Whether terms are confidential
    pub confidentiality_clause: Option<bool>,

    /// Conditions for terminating participation
    pub termination_conditions: Option<String>,
}

// ============================================================================
// Legal Opinion Schema
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct LegalOpinionSchema {
    /// Common fields
    #[serde(flatten)]
    pub common: CommonFields,

    /// Document identifier
    pub document_id: Option<String>,

    /// Hash of the legal opinion document
    pub doc_hash_legal_opinion: Option<String>,

    /// Name of law firm providing opinion
    pub law_firm_name: Option<String>,

    /// Date opinion was issued
    pub opinion_date: Option<String>,

    /// Jurisdiction of the opinion
    pub jurisdiction: Option<String>,

    /// Recipient of the opinion
    pub opinion_recipient: Option<String>,

    /// Scope of opinion (authority, enforceability, no conflict, no consent required)
    pub opinion_scope: Vec<String>,

    /// Assumptions underlying the opinion
    pub assumptions: Vec<String>,

    /// Qualifications or limitations (bankruptcy/insolvency laws, equitable principles)
    pub qualifications: Vec<String>,

    /// Whether enforceability opinion is provided
    pub enforceability_opinion: Option<bool>,

    /// Document hash referenced in opinion
    pub document_hash: Option<String>,
}

// ============================================================================
// Unified Extraction Result Enum
// ============================================================================

/// Wrapper for document-specific extraction results
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "document_type", rename_all = "snake_case")]
#[allow(dead_code)]
pub enum DocumentSpecificSchema {
    CreditAgreement(CreditAgreementSchema),
    FeeLetter(FeeLetterSchema),
    SecurityAgreement(SecurityAgreementSchema),
    Guaranty(GuarantySchema),
    Assignment(AssignmentSchema),
    Participation(ParticipationSchema),
    LegalOpinion(LegalOpinionSchema),
}

impl DocumentSpecificSchema {
    /// Get common fields from any document type
    #[allow(dead_code)]
    pub fn common_fields(&self) -> &CommonFields {
        match self {
            Self::CreditAgreement(s) => &s.common,
            Self::FeeLetter(s) => &s.common,
            Self::SecurityAgreement(s) => &s.common,
            Self::Guaranty(s) => &s.common,
            Self::Assignment(s) => &s.common,
            Self::Participation(s) => &s.common,
            Self::LegalOpinion(s) => &s.common,
        }
    }

    /// Get mutable common fields from any document type
    #[allow(dead_code)]
    pub fn common_fields_mut(&mut self) -> &mut CommonFields {
        match self {
            Self::CreditAgreement(s) => &mut s.common,
            Self::FeeLetter(s) => &mut s.common,
            Self::SecurityAgreement(s) => &mut s.common,
            Self::Guaranty(s) => &mut s.common,
            Self::Assignment(s) => &mut s.common,
            Self::Participation(s) => &mut s.common,
            Self::LegalOpinion(s) => &mut s.common,
        }
    }

    /// Get escalations from any document type
    #[allow(dead_code)]
    pub fn escalations(&self) -> &[Escalation] {
        &self.common_fields().escalations
    }

    /// Add an escalation to any document type
    #[allow(dead_code)]
    pub fn add_escalation(&mut self, escalation: Escalation) {
        self.common_fields_mut().escalations.push(escalation);
    }
}
