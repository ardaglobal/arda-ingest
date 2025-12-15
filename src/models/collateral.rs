use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Helper function to deserialize null as false for boolean fields
fn deserialize_null_as_false<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<bool>::deserialize(deserializer)?.unwrap_or(false))
}

/// Complete collateral package extracted from Security Agreements and Credit Agreements
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralPackage {
    // Identifiers
    pub grantor_name: Option<String>,
    pub secured_party_name: Option<String>,
    pub agreement_date: Option<String>,
    pub governing_law_jurisdiction: Option<String>,

    // Main collateral categories
    pub pledged_securities: Option<PledgedSecurities>,
    pub article_9_collateral: Article9Collateral,
    pub cash_collateral: Option<CashCollateral>,
    pub real_property_collateral: Option<RealPropertyCollateral>,
    pub proceeds_and_products: Option<ProceedsAndProducts>,

    // Exclusions
    pub excluded_assets: Option<Vec<ExcludedAsset>>,

    // Perfection requirements
    pub perfection_requirements: Option<PerfectionRequirements>,

    // Cross-collateralization
    pub cross_collateralization: CrossCollateralization,

    // Borrowing base (if applicable)
    pub borrowing_base: Option<BorrowingBase>,

    // Enforcement and release (combined)
    pub enforcement_and_release: Option<EnforcementAndRelease>,

    // OLD FIELDS - Kept for backward compatibility during migration
    // Will be removed in future cleanup after data migration
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enforcement_rights: Option<EnforcementRights>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_conditions: Option<ReleaseConditions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_value_metrics: Option<CollateralValueMetrics>,
}

/// Pledged securities (equity and debt instruments)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PledgedSecurities {
    pub pledged_equity: Vec<PledgedEquity>,
    pub pledged_debt: Vec<PledgedDebt>,
}

/// Pledged equity interests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PledgedEquity {
    pub issuer_name: Option<String>,
    pub equity_type: Option<String>, // "common stock", "preferred", "LLC interest", "partnership"
    pub percentage_pledged: Option<f32>, // 0-100
    pub certificate_numbers: Vec<String>,
    pub par_value: Option<f64>,
    pub schedule_reference: Option<String>, // e.g., "Schedule 5 to Perfection Certificate"
}

/// Pledged debt instruments
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PledgedDebt {
    pub obligor_name: Option<String>,
    pub principal_amount: Option<f64>,
    pub instrument_type: Option<String>, // "promissory note", "bond", "debenture"
    pub maturity_date: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub intercompany_flag: bool,
    pub schedule_reference: Option<String>,
}

/// Article 9 UCC collateral categories
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Article9Collateral {
    pub accounts: CollateralCategory,
    pub inventory: InventoryCollateral,
    pub equipment: CollateralCategory,
    pub intellectual_property: IntellectualProperty,
    pub deposit_accounts: DepositAccounts,
    pub investment_property: CollateralCategory,
    pub general_intangibles: CollateralCategory,
    pub chattel_paper: CollateralCategory,
    pub documents: CollateralCategory,
    pub goods: CollateralCategory,
    pub instruments: CollateralCategory,
    pub books_and_records: CollateralCategory,
    pub fixtures: CollateralCategory,
    pub letter_of_credit_rights: CollateralCategory,
    pub commercial_tort_claims: CommercialTortClaims,
}

/// Standard collateral category
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralCategory {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    pub description: Option<String>,
    pub eligibility_criteria: Option<Vec<String>>,
}

/// Inventory collateral with location tracking
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryCollateral {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    pub description: Option<String>,
    pub eligibility_criteria: Option<Vec<String>>,
    pub eligible_locations: Option<Vec<String>>,
    pub excluded_inventory: Option<Vec<String>>,
}

/// Intellectual property collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntellectualProperty {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    pub patents: IpCategory,
    pub trademarks: IpCategory,
    pub copyrights: IpCategory,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub trade_secrets: bool,
    pub excluded_ip: Option<Vec<String>>,
}

/// Intellectual property category
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpCategory {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub registration_required: bool,
    pub specific_items: Option<Vec<String>>, // Patent/trademark numbers if enumerated
}

/// Deposit accounts collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepositAccounts {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub control_agreements_required: bool,
    pub excluded_accounts: Option<Vec<String>>,
}

/// Commercial tort claims
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommercialTortClaims {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    pub specific_claims: Option<Vec<String>>,
}

/// Cash collateral provisions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashCollateral {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub cash_dominion_required: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub lockbox_required: bool,
    pub minimum_amount: Option<f64>,
}

/// Proceeds and products of collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProceedsAndProducts {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    pub description: Option<String>, // "all proceeds and products of any and all of the foregoing"
}

/// Real property collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealPropertyCollateral {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub included: bool,
    pub properties: Vec<Property>,
}

/// Individual property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Property {
    pub address: Option<String>,
    pub property_type: Option<String>, // "owned", "leasehold"
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub mortgage_required: bool,
}

/// Excluded assets
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExcludedAsset {
    pub asset_type: Option<String>,
    pub exclusion_reason: Option<String>,
    pub description: Option<String>,
}

/// Perfection requirements for security interest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfectionRequirements {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub ucc_filing_required: bool,
    pub ucc_filing_jurisdictions: Option<Vec<String>>,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub control_agreements_required: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub possession_required: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub intellectual_property_recordation: bool,
}

/// Cross-collateralization provisions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossCollateralization {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub applies_to_multiple_facilities: bool,
    pub secured_obligations_description: Option<String>,
}

/// Enforcement rights of secured party
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementRights {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub foreclosure_rights: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub self_help_repossession: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub notification_required: bool,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub commercially_reasonable_disposition: bool,
}

/// Release conditions for collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseConditions {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub automatic_release_on_asset_sale: bool,
    pub permitted_asset_dispositions_threshold: Option<f64>,
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub release_on_full_repayment: bool,
}

/// Collateral value metrics (borrowing base)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralValueMetrics {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub borrowing_base_applicable: bool,
    pub advance_rates: AdvanceRates,
    pub concentration_limits: Vec<ConcentrationLimit>,
}

/// Advance rates for borrowing base
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvanceRates {
    pub eligible_accounts: Option<f32>, // percentage
    pub eligible_inventory: Option<f32>,
    pub equipment: Option<f32>,
}

/// Concentration limit for borrowing base
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConcentrationLimit {
    pub limit_type: Option<String>, // "single obligor", "industry"
    pub maximum_percentage: Option<f32>,
}

/// Borrowing base collateral value metrics (replaces CollateralValueMetrics)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BorrowingBase {
    #[serde(default, deserialize_with = "deserialize_null_as_false")]
    pub borrowing_base_applicable: bool,
    pub advance_rates: AdvanceRates,
    pub concentration_limits: Vec<ConcentrationLimit>,
}

/// Combined enforcement rights and release conditions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementAndRelease {
    pub enforcement_rights: EnforcementRights,
    pub release_conditions: ReleaseConditions,
}

// ============================================================================
// QUERY & RESPONSE TYPES
// ============================================================================

/// Query parameters for filtering collaterals
#[derive(Debug, Clone, Serialize, Deserialize, Default, utoipa::IntoParams)]
pub struct CollateralQuery {
    /// Filter by source document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,

    /// Filter by grantor name (fuzzy match against normalized_grantor)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grantor_name: Option<String>,

    /// Filter by secured party name (fuzzy match against normalized_secured_party)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secured_party_name: Option<String>,

    /// Filter by presence of pledged securities
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_pledged_securities: Option<bool>,

    /// Filter by presence of Article 9 collateral
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_article_9: Option<bool>,

    /// Filter by presence of real property collateral
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_real_property: Option<bool>,

    /// Full-text search query (searches collateral_package JSON)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,

    /// Maximum number of collaterals to return
    #[serde(default = "default_collateral_limit")]
    pub limit: usize,

    /// Number of collaterals to skip for pagination
    #[serde(default)]
    pub offset: usize,
}

fn default_collateral_limit() -> usize {
    50
}

/// Response containing filtered collaterals with pagination metadata
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CollateralQueryResponse {
    /// Array of collateral packages
    pub collaterals: Vec<Value>,

    /// Total count of collaterals matching filters (before pagination)
    pub total: usize,

    /// Number of collaterals in this response
    pub count: usize,

    /// Limit used for pagination
    pub limit: usize,

    /// Offset used for pagination
    pub offset: usize,
}
