use serde::{Deserialize, Serialize};
use serde_json::Value;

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
        }
    }
}
