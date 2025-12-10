use serde::{Deserialize, Serialize};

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
    pub cash_collateral: CashCollateral,
    pub real_property_collateral: Option<RealPropertyCollateral>,
    pub proceeds_and_products: ProceedsAndProducts,

    // Exclusions
    pub excluded_assets: Vec<ExcludedAsset>,

    // Perfection requirements
    pub perfection_requirements: PerfectionRequirements,

    // Covenants
    pub collateral_maintenance_covenants: Vec<CollateralCovenant>,

    // Cross-collateralization
    pub cross_collateralization: CrossCollateralization,

    // Enforcement
    pub enforcement_rights: EnforcementRights,
    pub release_conditions: ReleaseConditions,

    // Borrowing base (if applicable)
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
    pub investment_property: bool,
    pub general_intangibles: CollateralCategory,
    pub chattel_paper: bool,
    pub documents: bool,
    pub instruments: bool,
    pub letter_of_credit_rights: bool,
    pub commercial_tort_claims: CommercialTortClaims,
}

/// Standard collateral category
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralCategory {
    pub included: bool,
    pub description: Option<String>,
    pub eligibility_criteria: Option<Vec<String>>,
}

/// Inventory collateral with location tracking
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryCollateral {
    pub included: bool,
    pub description: Option<String>,
    pub eligibility_criteria: Option<Vec<String>>,
    pub eligible_locations: Option<Vec<String>>,
    pub excluded_inventory: Option<Vec<String>>,
}

/// Intellectual property collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntellectualProperty {
    pub included: bool,
    pub patents: IpCategory,
    pub trademarks: IpCategory,
    pub copyrights: IpCategory,
    pub trade_secrets: bool,
    pub excluded_ip: Option<Vec<String>>,
}

/// Intellectual property category
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpCategory {
    pub included: bool,
    pub registration_required: bool,
    pub specific_items: Option<Vec<String>>, // Patent/trademark numbers if enumerated
}

/// Deposit accounts collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepositAccounts {
    pub included: bool,
    pub control_agreements_required: bool,
    pub excluded_accounts: Option<Vec<String>>,
}

/// Commercial tort claims
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommercialTortClaims {
    pub included: bool,
    pub specific_claims: Option<Vec<String>>,
}

/// Cash collateral provisions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashCollateral {
    pub included: bool,
    pub cash_dominion_required: bool,
    pub lockbox_required: bool,
    pub minimum_amount: Option<f64>,
}

/// Proceeds and products of collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProceedsAndProducts {
    pub included: bool,
    pub description: Option<String>, // "all proceeds and products of any and all of the foregoing"
}

/// Real property collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealPropertyCollateral {
    pub included: bool,
    pub properties: Vec<Property>,
}

/// Individual property
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Property {
    pub address: Option<String>,
    pub property_type: Option<String>, // "owned", "leasehold"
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
    pub ucc_filing_required: bool,
    pub ucc_filing_jurisdictions: Option<Vec<String>>,
    pub control_agreements_required: bool,
    pub possession_required: bool,
    pub intellectual_property_recordation: IpRecordation,
}

/// IP recordation requirements
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpRecordation {
    pub uspto_filing_required: bool,
    pub copyright_office_filing_required: bool,
}

/// Collateral maintenance covenant
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralCovenant {
    pub covenant_type: Option<String>, // "eligibility", "concentration", "appraisal"
    pub requirement: Option<String>,
    pub frequency: Option<String>, // "daily", "monthly", "quarterly"
}

/// Cross-collateralization provisions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossCollateralization {
    pub applies_to_multiple_facilities: bool,
    pub secured_obligations_description: Option<String>,
}

/// Enforcement rights of secured party
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnforcementRights {
    pub foreclosure_rights: bool,
    pub self_help_repossession: bool,
    pub notification_required: bool,
    pub commercially_reasonable_disposition: bool,
}

/// Release conditions for collateral
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseConditions {
    pub automatic_release_on_asset_sale: bool,
    pub permitted_asset_dispositions_threshold: Option<f64>,
    pub release_on_full_repayment: bool,
}

/// Collateral value metrics (borrowing base)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollateralValueMetrics {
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
