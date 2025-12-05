#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Request to create a single loan tape record
/// Updated to use company names instead of UUIDs (server-side resolution)
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CreateLoanTapeRequest {
    /// Originating company name (server will resolve to UUID or create company)
    pub originator_name: String,

    /// Investing company name (required - server will resolve to UUID or create company)
    pub investor_name: String,

    /// Borrowing company name (optional third party)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower_name: Option<String>,

    /// Principal amount of the deal
    pub principal_amount: String,

    /// Current outstanding balance
    pub outstanding_balance: String,

    /// Interest rate in basis points (e.g., 875 = 8.75%)
    pub interest_rate_bps: i32,

    /// Deal status: originated, active, paid_off, closed, defaulted
    pub deal_status: String,

    /// Origination date and time
    pub originated_at: DateTime<Utc>,

    /// Custom deal identifier (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_deal_id: Option<String>,

    /// Deal title
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,

    /// Deal description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Asset class
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_class: Option<String>,

    /// Industry sector
    #[serde(skip_serializing_if = "Option::is_none")]
    pub industry: Option<String>,

    /// Geographic region
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,

    /// Risk level: low, medium, high
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<String>,

    /// Maturity date (optional)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maturity_date: Option<DateTime<Utc>>,

    /// Payment frequency: daily, weekly, biweekly, monthly, quarterly, etc.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_frequency: Option<String>,

    /// Collateral type (free text)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_type: Option<String>,

    /// Collateral value in USD
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_value: Option<String>,

    /// Loan-to-Value ratio (0-1 range, e.g., 0.7143 = 71.43%)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ltv_ratio: Option<String>,

    /// Debt Service Coverage Ratio
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dscr: Option<String>,

    /// Numeric credit score (300-850)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit_score: Option<i32>,

    /// Whether this deal is included in a ZK proof batch
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof_included: Option<bool>,

    /// Blockchain transaction hash for state transitions
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_transition_hash: Option<String>,

    /// Source document ID from ingestion service (links deal to original document)
    /// This allows ARDA Credit Server to track which document the deal was extracted from
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<Uuid>,
}

/// Complete loan tape record response with all computed and joined data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanTapeRecord {
    /// Deal UUID (system identifier)
    pub loan_id: Uuid,

    /// Originating company ID
    pub originator_id: Uuid,

    /// Originating company name (from companies table)
    pub originator_name: String,

    /// Originator KYB status (from companies table)
    pub originator_kyb_status: String,

    /// Principal amount
    pub principal_amount: String,

    /// Current outstanding balance
    pub outstanding_balance: String,

    /// Interest rate in basis points
    pub interest_rate_bps: i32,

    /// Interest rate as APR percentage (computed)
    pub interest_rate_apr: String,

    /// Deal status
    pub loan_status: String,

    /// Origination timestamp
    pub originated_at: DateTime<Utc>,

    /// Total number of payments made (from deal_payments table)
    pub total_payments_made: i64,

    /// Total interest paid (from deal_payments table)
    pub total_interest_paid: String,

    /// Whether included in ZK proof batch
    pub proof_included: bool,

    /// Record creation timestamp
    pub created_at: DateTime<Utc>,

    /// Record last update timestamp
    pub updated_at: DateTime<Utc>,

    /// Custom deal identifier (user-defined)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deal_id: Option<String>,

    /// Deal title
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deal_title: Option<String>,

    /// Investing company ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_id: Option<Uuid>,

    /// Investing company name (from companies table)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_name: Option<String>,

    /// Investor KYB status (from companies table)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_kyb_status: Option<String>,

    /// Asset class
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_class: Option<String>,

    /// Borrower industry (from originator company)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower_industry: Option<String>,

    /// Geographic region
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,

    /// Risk level
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<String>,

    /// Maturity date
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maturity_date: Option<DateTime<Utc>>,

    /// Days until maturity (computed)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days_to_maturity: Option<i32>,

    /// Payment frequency
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_frequency: Option<String>,

    /// Collateral type
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_type: Option<String>,

    /// Collateral value
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_value: Option<String>,

    /// Loan-to-Value ratio
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ltv_ratio: Option<String>,

    /// Debt Service Coverage Ratio
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dscr: Option<String>,

    /// Credit score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit_score: Option<i32>,

    /// Last payment date (from deal_payments table)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_payment_date: Option<DateTime<Utc>>,

    /// Last payment amount (from deal_payments table)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_payment_amount: Option<String>,

    /// State transition hash (as hex string)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_transition_hash: Option<String>,
}

#[allow(dead_code)]
/// Single loan tape record response (wrapper for consistency)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanTapeResponse {
    pub record: LoanTapeRecord,
}

/// Request to create multiple loan tape records in bulk
/// Updated to include user_id for company validation and auto-creation
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BulkCreateLoanTapeRequest {
    /// Document ID from ingestion service (references the uploaded loan tape CSV/Excel)
    /// This allows ARDA Credit Server to link all records back to the original uploaded file
    pub document_id: Uuid,

    /// User ID for validation and company association
    /// The user must be a member of the consistent company (originator or investor)
    pub user_id: String,

    /// Array of loan tape records to create
    pub records: Vec<CreateLoanTapeRequest>,
}

/// Bulk create response
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct BulkLoanTapeResponse {
    pub success: bool,
    pub created_count: usize,
    pub records: Vec<LoanTapeRecord>,
}

#[allow(dead_code)]
/// Paginated response for loan tape records
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanTapeListResponse {
    /// Array of loan tape records
    pub records: Vec<LoanTapeRecord>,

    /// Total number of records matching the query
    pub total: i64,

    /// Number of records in this response
    pub count: usize,

    /// Offset used for pagination
    pub offset: i64,

    /// Limit used for pagination
    pub limit: i64,
}

#[allow(dead_code)]
/// Query parameters for listing loan tape records
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ListLoanTapeQuery {
    /// Filter by status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,

    /// Maximum number of records to return
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<i64>,

    /// Number of records to skip for pagination
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<i64>,
}

/// Correlation status tracking the lifecycle of a loan tape entry
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CorrelationStatus {
    /// Entry uploaded but not yet correlated with documents
    Pending,
    /// Matching suggestions have been generated
    PendingSuggestions,
    /// At least one document has been confirmed for this entry
    Confirmed,
    /// Manually associated by user
    ManuallyAssociated,
}

impl Default for CorrelationStatus {
    fn default() -> Self {
        Self::Pending
    }
}

/// Data extracted from a single row in a loan tape CSV/Excel file
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LoanTapeEntryData {
    /// Custom deal/loan identifier from CSV
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deal_id: Option<String>,

    /// Borrower company name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower_name: Option<String>,

    /// Lender/originator company name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lender_name: Option<String>,

    /// Investor company name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_name: Option<String>,

    /// Principal amount (as string from CSV)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub principal_amount: Option<String>,

    /// Outstanding balance (as string from CSV)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outstanding_balance: Option<String>,

    /// Interest rate (as string from CSV, may be in various formats)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interest_rate: Option<String>,

    /// Origination date (as string from CSV)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origination_date: Option<String>,

    /// Maturity date (as string from CSV)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maturity_date: Option<String>,

    /// Deal status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deal_status: Option<String>,

    /// All raw CSV data for this row (field name -> value)
    pub raw_data: serde_json::Value,
}

/// Individual loan tape entry representing a single row from uploaded loan tape
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LoanTapeEntry {
    /// Unique entry ID
    pub id: Uuid,

    /// Source CSV/Excel document ID
    pub source_document_id: Uuid,

    /// Row number in the source file (1-indexed)
    pub row_number: usize,

    /// User ID who uploaded this loan tape
    pub user_id: String,

    /// Loan tape record ID after creation in ARDA Credit Server
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_record_id: Option<Uuid>,

    /// Extracted and normalized data from this row
    pub data: LoanTapeEntryData,

    /// Current correlation status
    #[serde(default)]
    pub correlation_status: CorrelationStatus,

    /// List of document IDs associated with this entry
    #[serde(default)]
    pub associated_document_ids: Vec<Uuid>,

    /// Number of confirmed associations
    #[serde(default)]
    pub confirmed_association_count: usize,

    /// Timestamp when entry was created
    pub created_at: DateTime<Utc>,

    /// Timestamp when entry was last updated
    pub updated_at: DateTime<Utc>,
}

impl LoanTapeEntry {
    /// Create a new loan tape entry from CSV row data
    pub fn new(
        source_document_id: Uuid,
        row_number: usize,
        user_id: impl Into<String>,
        data: LoanTapeEntryData,
    ) -> Self {
        let now = Utc::now();

        Self {
            id: Uuid::new_v4(),
            source_document_id,
            row_number,
            user_id: user_id.into(),
            loan_tape_record_id: None,
            data,
            correlation_status: CorrelationStatus::default(),
            associated_document_ids: Vec::new(),
            confirmed_association_count: 0,
            created_at: now,
            updated_at: now,
        }
    }

    /// Associate a document with this entry
    pub fn add_associated_document(&mut self, document_id: Uuid) {
        if !self.associated_document_ids.contains(&document_id) {
            self.associated_document_ids.push(document_id);
            self.updated_at = Utc::now();
        }
    }

    /// Remove a document association
    pub fn remove_associated_document(&mut self, document_id: &Uuid) {
        if let Some(pos) = self
            .associated_document_ids
            .iter()
            .position(|id| id == document_id)
        {
            self.associated_document_ids.remove(pos);
            self.updated_at = Utc::now();
        }
    }

    /// Update correlation status
    pub fn update_status(&mut self, status: CorrelationStatus) {
        self.correlation_status = status;
        self.updated_at = Utc::now();
    }

    /// Set loan tape record ID after creation in ARDA Credit Server
    pub fn set_loan_tape_record_id(&mut self, record_id: Uuid) {
        self.loan_tape_record_id = Some(record_id);
        self.updated_at = Utc::now();
    }

    /// Check if this entry has any confirmed associations
    pub fn has_confirmed_associations(&self) -> bool {
        self.confirmed_association_count > 0
    }
}

/// Response containing loan tape entries
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct LoanTapeEntriesResponse {
    /// List of entries
    pub entries: Vec<LoanTapeEntry>,

    /// Total count (before pagination)
    pub total: usize,

    /// Limit used
    pub limit: usize,

    /// Offset used
    pub offset: usize,
}

/// Query parameters for listing loan tape entries
#[derive(Debug, Clone, Serialize, Deserialize, Default, utoipa::IntoParams)]
pub struct ListLoanTapeEntriesQuery {
    /// Filter by source document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_document_id: Option<Uuid>,

    /// Filter by correlation status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correlation_status: Option<CorrelationStatus>,

    /// Maximum number of entries to return
    #[serde(default = "default_entries_limit")]
    pub limit: usize,

    /// Number of entries to skip for pagination
    #[serde(default)]
    pub offset: usize,
}

fn default_entries_limit() -> usize {
    50
}
