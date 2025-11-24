use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Temporary placeholder for CreateLoanTapeRequest
/// This will be replaced when the loan tape API is fully implemented
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateLoanTapeRequest {
    pub originator_id: Uuid,
    pub investor_id: Uuid,
    pub principal_amount: String,
    pub outstanding_balance: String,
    pub interest_rate_bps: Option<i32>,
    pub deal_status: String,
    pub originated_at: Option<DateTime<Utc>>,
    pub custom_deal_id: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub asset_class: Option<String>,
    pub industry: Option<String>,
    pub region: Option<String>,
    pub risk_level: Option<String>,
    pub maturity_date: Option<DateTime<Utc>>,
    pub payment_frequency: Option<String>,
    pub collateral_type: Option<String>,
    pub collateral_value: Option<String>,
    pub ltv_ratio: Option<f64>,
    pub dscr: Option<f64>,
    pub credit_score: Option<i32>,
    pub proof_included: Option<bool>,
    pub state_transition_hash: Option<String>,
}
