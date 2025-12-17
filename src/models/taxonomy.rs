use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Enum representing all supported taxonomy document types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "document_type", rename_all = "snake_case")]
pub enum TaxonomyDocument {
    CreditAgreement(CreateCreditAgreementApiRequest),
    FeeLetter(CreateFeeLetterApiRequest),
    Guaranty(CreateGuarantyApiRequest),
    SecurityAgreement(CreateSecurityAgreementApiRequest),
    AccountControlAgreement(CreateAccountControlAgreementApiRequest),
    LegalOpinion(CreateLegalOpinionApiRequest),
    UccFinancingStatement(CreateUccFinancingStatementApiRequest),
    AssignmentAssumptionAgreement(CreateAssignmentAssumptionAgreementApiRequest),
    ParticipationAgreement(CreateParticipationAgreementApiRequest),
    SsiRecord(CreateSsiRecordApiRequest),
    SecondaryTrade(CreateSecondaryTradeApiRequest),
}

/// Credit Agreement creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCreditAgreementApiRequest {
    // Required fields
    pub document_id: String,
    pub executed_pdf_hash: String,
    pub effective_date: String,
    pub maturity_date: String,
    pub closing_date: String,
    pub governing_law: String,
    pub borrower_legal_name: String,
    pub agent_or_lender: String,
    pub guarantors_present: bool,
    pub facility_type: String,
    pub committed_amount: String,
    pub repayment_type: String,
    pub reference_rate: String,
    pub margin_bps: i32,
    pub secured_flag: bool,

    // Optional fields - using flatten to accept any additional fields from NuExtract
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Fee Letter creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFeeLetterApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash_fee_letter: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Guaranty creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGuarantyApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,
    pub guarantor_name: String,
    pub beneficiary: String,
    pub guarantee_type: String,
    pub coverage_scope: String,
    pub effective_date: String,
    pub governing_law: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Security Agreement creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSecurityAgreementApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,
    pub grantor: String,
    pub secured_party: String,
    pub collateral_scope_summary: String,
    pub perfection_methods: Vec<String>,
    pub governing_law: String,
    pub effective_date: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Account Control Agreement creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAccountControlAgreementApiRequest {
    // Required fields
    pub document_id: String,
    pub agreement_type: String,
    pub doc_hash: String,
    pub debtor_name: String,
    pub secured_party: String,
    pub bank_name: String,
    pub control_level: String,
    pub effective_date: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Legal Opinion creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLegalOpinionApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// UCC Financing Statement creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateUccFinancingStatementApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Assignment & Assumption Agreement creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAssignmentAssumptionAgreementApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Participation Agreement creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateParticipationAgreementApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// SSI Record creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSsiRecordApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Secondary Trade creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSecondaryTradeApiRequest {
    // Required fields
    pub document_id: String,
    pub doc_hash: String,

    // Optional fields
    #[serde(flatten)]
    pub additional_fields: Option<Value>,
}

/// Collateral creation request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCollateralApiRequest {
    /// Collateral name (required)
    pub name: String,
    /// Collateral address (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Collateral type (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_type: Option<String>,
    /// Custom ID (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    /// Description (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Additional metadata (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<Value>,
}

/// Batch operation response for collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchOperationResponse {
    pub success_count: i32,
    pub error_count: i32,
    pub total: i32,
    pub successful_ids: Vec<String>,
    pub errors: Vec<BatchError>,
}

/// Individual error in batch operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchError {
    pub index: Option<i32>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Response from taxonomy API endpoints
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyResponse {
    pub id: String,
    #[serde(flatten)]
    pub data: Value,
}
