use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Request to create a single loan tape record
/// Updated to use company names instead of UUIDs (server-side resolution)
#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// Single loan tape record response (wrapper for consistency)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanTapeResponse {
    pub record: LoanTapeRecord,
}

/// Request to create multiple loan tape records in bulk
/// Updated to include user_id for company validation and auto-creation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkCreateLoanTapeRequest {
    /// User ID for validation and company association
    /// The user must be a member of the consistent company (originator or investor)
    pub user_id: String,

    /// Array of loan tape records to create
    pub records: Vec<CreateLoanTapeRequest>,
}

/// Bulk create response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkLoanTapeResponse {
    pub success: bool,
    pub created_count: usize,
    pub records: Vec<LoanTapeRecord>,
}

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
