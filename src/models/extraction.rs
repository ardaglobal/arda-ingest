use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use crate::models::document_types::DocumentType;
use crate::models::covenant::Covenant;

/// NuExtract extraction schema for general document analysis
///
/// This schema is designed to extract structured information from
/// various financial/legal document types before mapping to specific
/// taxonomy types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralExtractionSchema {
    /// Document metadata and classification
    pub document_info: DocumentInfo,

    /// Key parties and entities mentioned
    pub parties: Vec<Party>,

    /// Financial terms and conditions
    pub financial_terms: Vec<FinancialTerm>,

    /// Dates and deadlines
    pub dates: Vec<DateInfo>,

    /// Responsibilities and obligations
    pub responsibilities: Vec<Responsibility>,

    /// Covenants (for credit agreements)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covenants: Vec<Covenant>,

    /// Additional unstructured extractions
    #[serde(default)]
    pub additional_fields: Value,
}

/// Template for NuExtract - empty strings indicate extraction targets
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionTemplate {
    pub document_info: DocumentInfoTemplate,
    pub parties: Vec<PartyTemplate>,
    pub financial_terms: Vec<FinancialTermTemplate>,
    pub dates: Vec<DateInfoTemplate>,
    pub responsibilities: Vec<ResponsibilityTemplate>,
    #[serde(default)]
    pub covenants: Vec<CovenantTemplate>,
}

/// Document classification and metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentInfo {
    /// Document type (e.g., "Credit Agreement", "Fee Letter", etc.)
    pub document_type: Option<String>,

    /// Document title or name
    pub title: Option<String>,

    /// Brief summary or purpose
    pub summary: Option<String>,

    /// Governing law or jurisdiction
    pub governing_law: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentInfoTemplate {
    pub document_type: String,
    pub title: String,
    pub summary: String,
    pub governing_law: String,
}

/// Party or entity information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Party {
    /// Role or type (e.g., "Borrower", "Lender", "Agent", "Guarantor")
    pub role: Option<String>,

    /// Legal name of the party
    pub name: Option<String>,

    /// Description or responsibilities
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyTemplate {
    pub role: String,
    pub name: String,
    pub description: String,
}

/// Financial term or condition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialTerm {
    /// Term type (e.g., "Interest Rate", "Fee", "Amount", "Margin")
    pub term_type: Option<String>,

    /// Value or amount
    pub value: Option<String>,

    /// Additional description or conditions
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialTermTemplate {
    pub term_type: String,
    pub value: String,
    pub description: String,
}

/// Date information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateInfo {
    /// Date type (e.g., "Effective Date", "Maturity Date", "Closing Date")
    pub date_type: Option<String>,

    /// Date value (ISO format preferred, but flexible)
    pub date: Option<String>,

    /// Context or description
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateInfoTemplate {
    pub date_type: String,
    pub date: String,
    pub description: String,
}

/// Responsibility or obligation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Responsibility {
    /// Party or role responsible
    pub party: Option<String>,

    /// Type of responsibility (e.g., "Primary", "Secondary", "Reporting")
    pub responsibility_type: Option<String>,

    /// Description of the responsibility
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponsibilityTemplate {
    pub party: String,
    pub responsibility_type: String,
    pub description: String,
}

/// Covenant template for extraction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CovenantTemplate {
    pub covenant_type: String,
    pub subtype: String,
    pub definition: String,
    pub test_frequency: String,
    pub requirements: Value,
    pub actions_on_breach: Vec<String>,
    pub section_reference: String,
}

/// Result from NuExtract processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionResult {
    /// Extracted structured data
    pub extraction: GeneralExtractionSchema,

    /// Section of text that was processed
    pub source_text: String,

    /// Processing metadata
    pub metadata: ExtractionMetadata,
}

/// Metadata about extraction processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionMetadata {
    /// Model version used
    pub model_version: Option<String>,

    /// Processing time in milliseconds
    pub processing_time_ms: Option<f64>,

    /// Confidence score (if provided)
    pub confidence: Option<f64>,

    /// Any warnings or notices
    #[serde(default)]
    pub warnings: Vec<String>,
}

impl ExtractionTemplate {
    /// Create the default extraction template for NuExtract
    ///
    /// This template defines what fields NuExtract should extract.
    /// Empty strings indicate extraction targets.
    pub fn default_template() -> Self {
        Self {
            document_info: DocumentInfoTemplate {
                document_type: String::new(),
                title: String::new(),
                summary: String::new(),
                governing_law: String::new(),
            },
            parties: vec![PartyTemplate {
                role: String::new(),
                name: String::new(),
                description: String::new(),
            }],
            financial_terms: vec![FinancialTermTemplate {
                term_type: String::new(),
                value: String::new(),
                description: String::new(),
            }],
            dates: vec![DateInfoTemplate {
                date_type: String::new(),
                date: String::new(),
                description: String::new(),
            }],
            responsibilities: vec![ResponsibilityTemplate {
                party: String::new(),
                responsibility_type: String::new(),
                description: String::new(),
            }],
            covenants: vec![CovenantTemplate {
                covenant_type: String::new(),
                subtype: String::new(),
                definition: String::new(),
                test_frequency: String::new(),
                requirements: json!({}),
                actions_on_breach: vec![String::new()],
                section_reference: String::new(),
            }],
        }
    }

    /// Create a template focused on extracting parties and responsibilities
    ///
    /// Useful for documents like the "Actors" example that focus on
    /// roles and responsibilities.
    pub fn actors_template() -> Self {
        Self {
            document_info: DocumentInfoTemplate {
                document_type: String::new(),
                title: String::new(),
                summary: String::new(),
                governing_law: String::new(),
            },
            parties: vec![PartyTemplate {
                role: String::new(),
                name: String::new(),
                description: String::new(),
            }],
            financial_terms: vec![],
            dates: vec![],
            responsibilities: vec![ResponsibilityTemplate {
                party: String::new(),
                responsibility_type: String::new(),
                description: String::new(),
            }],
            covenants: vec![],
        }
    }

    /// Create a template focused on extracting financial terms
    ///
    /// Useful for Credit Agreements, Fee Letters, etc.
    pub fn financial_template() -> Self {
        Self {
            document_info: DocumentInfoTemplate {
                document_type: String::new(),
                title: String::new(),
                summary: String::new(),
                governing_law: String::new(),
            },
            parties: vec![PartyTemplate {
                role: String::new(),
                name: String::new(),
                description: String::new(),
            }],
            financial_terms: vec![FinancialTermTemplate {
                term_type: String::new(),
                value: String::new(),
                description: String::new(),
            }],
            dates: vec![DateInfoTemplate {
                date_type: String::new(),
                date: String::new(),
                description: String::new(),
            }],
            responsibilities: vec![],
            covenants: vec![],
        }
    }

    /// Create a document-specific template based on document type
    ///
    /// Returns a JSON template matching the schema defined in the docs folder
    /// for the specified document type. Falls back to default_template if
    /// document type is Generic or unrecognized.
    pub fn for_document_type(doc_type: DocumentType) -> Value {
        match doc_type {
            DocumentType::CreditAgreement => Self::credit_agreement_template(),
            DocumentType::FeeLetter => Self::fee_letter_template(),
            DocumentType::SecurityAgreement => Self::security_agreement_template(),
            DocumentType::Guaranty => Self::guaranty_template(),
            DocumentType::Assignment => Self::assignment_template(),
            DocumentType::Participation => Self::participation_template(),
            DocumentType::LegalOpinion => Self::legal_opinion_template(),
            DocumentType::Generic => serde_json::to_value(Self::default_template()).unwrap(),
        }
    }

    /// Credit Agreement extraction template
    fn credit_agreement_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_credit_agreement": "",
            "facility_amount": "",
            "interest_rate": "",
            "currency": "",
            "maturity_date": "",
            "covenants": [{
                "covenant_type": "",
                "subtype": "",
                "definition": "",
                "test_frequency": "",
                "requirements": {},
                "actions_on_breach": [""],
                "section_reference": ""
            }],
            "events_of_default": [""],
            "governing_law": "",
            "amendment_mechanics": ""
        })
    }

    /// Fee Letter extraction template
    fn fee_letter_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_fee_letter": "",
            "fee_type": [""],
            "fee_amount": {},
            "currency": "",
            "payment_timing": "",
            "payer_party": [""],
            "payee_party": [""],
            "effective_date": "",
            "confidentiality_flag": null,
            "governing_law": "",
            "amendment_reference": "",
            "signature_block": {}
        })
    }

    /// Security Agreement extraction template
    fn security_agreement_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_security_agreement": "",
            "grantor_name": "",
            "secured_party_name": "",
            "collateral_scope": "",
            "collateral_exclusions": "",
            "perfection_method": "",
            "jurisdiction_of_perfection": "",
            "cross_collateralization_flag": null,
            "obligations_secured": "",
            "enforcement_rights": "",
            "release_conditions": "",
            "governing_law": "",
            "ucc_filing_flag": null,
            "attached_exhibits": [""]
        })
    }

    /// Guaranty Agreement extraction template
    fn guaranty_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_guaranty": "",
            "guarantor_legal_name": "",
            "recourse_type": "",
            "coverage_scope": "",
            "liability_cap": null,
            "termination_clause": null,
            "subrogation_waiver": null,
            "governing_law": "",
            "financial_reporting_flag": null,
            "subordinated_intercompany_debt_flag": null,
            "events_of_default": [""]
        })
    }

    /// Assignment Agreement extraction template
    fn assignment_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "assignment_id": "",
            "doc_hash_assignment": "",
            "effective_date": "",
            "assignor_name": "",
            "assignee_name": "",
            "borrower_name": "",
            "administrative_agent": "",
            "credit_agreement_reference": "",
            "assigned_commitment_amount": "",
            "assigned_outstanding_amount": "",
            "purchase_price": "",
            "agent_consent_required": null,
            "borrower_consent_required": null,
            "register_update_ack": null,
            "governing_law": "",
            "signature_blocks": {}
        })
    }

    /// Participation Agreement extraction template
    fn participation_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "participation_id": "",
            "doc_hash_participation": "",
            "effective_date": "",
            "grantor_name": "",
            "participant_name": "",
            "credit_agreement_reference": "",
            "participation_percentage": "",
            "participation_amount": "",
            "governing_law": "",
            "voting_rights_clause": null,
            "payment_trust_clause": null,
            "default_notification_clause": null,
            "confidentiality_clause": null,
            "termination_conditions": ""
        })
    }

    /// Legal Opinion extraction template
    fn legal_opinion_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_legal_opinion": "",
            "law_firm_name": "",
            "opinion_date": "",
            "jurisdiction": "",
            "opinion_recipient": "",
            "opinion_scope": [""],
            "assumptions": [""],
            "qualifications": [""],
            "enforceability_opinion": null,
            "document_hash": ""
        })
    }
}
