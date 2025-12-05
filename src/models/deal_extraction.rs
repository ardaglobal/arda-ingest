use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Confidence level for extracted party roles
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfidenceLevel {
    /// High confidence: Specific role explicitly found (e.g., "Administrative Agent")
    High,
    /// Medium confidence: Generic role found (e.g., "Lender")
    Medium,
    /// Low confidence: Inferred from context without explicit role
    Low,
    /// Ambiguous: Multiple conflicting roles found, requires human review
    Ambiguous,
}

impl Default for ConfidenceLevel {
    fn default() -> Self {
        Self::Medium
    }
}

/// Deal-level information extracted from documents (PDFs, credit agreements, etc.)
/// This structure represents raw extracted data before transformation to loan tape format.
/// Company names are stored as strings and will be resolved to UUIDs during transformation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DealExtractionResult {
    /// Originating company name (extracted text)
    /// In credit agreements: Lender, Administrative Agent, Issuing Lender
    #[serde(skip_serializing_if = "Option::is_none")]
    pub originator_name: Option<String>,

    /// Investing company name (extracted text)
    /// In credit agreements: Lead Arranger, Book Runner, Administrative Agent
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_name: Option<String>,

    /// Borrower company name (extracted text)
    /// The company or entity receiving the loan
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower_name: Option<String>,

    /// Confidence level for originator extraction
    #[serde(default)]
    pub originator_confidence: ConfidenceLevel,

    /// Confidence level for investor extraction
    #[serde(default)]
    pub investor_confidence: ConfidenceLevel,

    /// Confidence level for borrower extraction
    #[serde(default)]
    pub borrower_confidence: ConfidenceLevel,

    /// Extraction warnings and ambiguity flags
    #[serde(default)]
    pub extraction_warnings: Vec<String>,

    /// Principal amount of the deal (as extracted text, e.g., "$1,000,000" or "1000000.00")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub principal_amount: Option<String>,

    /// Current outstanding balance
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outstanding_balance: Option<String>,

    /// Interest rate in basis points OR percentage
    /// Can be extracted as "875 bps", "8.75%", or just "8.75"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interest_rate: Option<String>,

    /// Deal/loan status (originated, active, paid_off, closed, defaulted)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deal_status: Option<String>,

    /// Origination date (parsed from extracted text)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub originated_at: Option<String>,

    /// Maturity date
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maturity_date: Option<String>,

    /// Custom deal identifier from document
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_deal_id: Option<String>,

    /// Deal title or description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,

    /// Detailed deal description or purpose
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,

    /// Industry sector (e.g., "Healthcare", "Real Estate", "Technology")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub industry: Option<String>,

    /// Asset class (e.g., "Senior Secured Loan", "Mezzanine Debt")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset_class: Option<String>,

    /// Geographic region
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,

    /// Risk level assessment: low, medium, high
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk_level: Option<String>,

    /// Payment frequency (daily, weekly, monthly, quarterly, etc.)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payment_frequency: Option<String>,

    /// Collateral type description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_type: Option<String>,

    /// Collateral value
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collateral_value: Option<String>,

    /// Loan-to-Value ratio (can be percentage or decimal)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ltv_ratio: Option<String>,

    /// Debt Service Coverage Ratio
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dscr: Option<String>,

    /// Credit score (300-850)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credit_score: Option<String>,

    /// Confidence score for the extraction (0.0 - 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
}

impl Default for DealExtractionResult {
    fn default() -> Self {
        Self {
            originator_name: None,
            investor_name: None,
            borrower_name: None,
            originator_confidence: ConfidenceLevel::default(),
            investor_confidence: ConfidenceLevel::default(),
            borrower_confidence: ConfidenceLevel::default(),
            extraction_warnings: Vec::new(),
            principal_amount: None,
            outstanding_balance: None,
            interest_rate: None,
            deal_status: None,
            originated_at: None,
            maturity_date: None,
            custom_deal_id: None,
            title: None,
            description: None,
            industry: None,
            asset_class: None,
            region: None,
            risk_level: None,
            payment_frequency: None,
            collateral_type: None,
            collateral_value: None,
            ltv_ratio: None,
            dscr: None,
            credit_score: None,
            confidence: None,
        }
    }
}

impl DealExtractionResult {
    /// Check if the extraction is empty (no meaningful data extracted)
    pub fn is_empty(&self) -> bool {
        // Check critical fields - if all are None/empty, consider it empty
        let has_originator = self
            .originator_name
            .as_ref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_borrower = self
            .borrower_name
            .as_ref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_amount = self
            .principal_amount
            .as_ref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        // If none of the critical fields are populated, it's empty
        !has_originator && !has_borrower && !has_amount
    }

    /// Merge another extraction result into this one
    /// Keeps the first non-None value for each field (self takes priority)
    pub fn merge_with(&mut self, other: &DealExtractionResult) {
        macro_rules! merge_field {
            ($field:ident) => {
                if self.$field.is_none()
                    || self
                        .$field
                        .as_ref()
                        .map(|s| s.trim().is_empty())
                        .unwrap_or(true)
                {
                    if let Some(value) = &other.$field {
                        if !value.trim().is_empty() {
                            self.$field = Some(value.clone());
                        }
                    }
                }
            };
        }

        // Merge party names and update confidence levels
        if self.originator_name.is_none()
            || self
                .originator_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            if let Some(value) = &other.originator_name {
                if !value.trim().is_empty() {
                    self.originator_name = Some(value.clone());
                    self.originator_confidence = other.originator_confidence;
                }
            }
        }

        if self.investor_name.is_none()
            || self
                .investor_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            if let Some(value) = &other.investor_name {
                if !value.trim().is_empty() {
                    self.investor_name = Some(value.clone());
                    self.investor_confidence = other.investor_confidence;
                }
            }
        }

        if self.borrower_name.is_none()
            || self
                .borrower_name
                .as_ref()
                .map(|s| s.trim().is_empty())
                .unwrap_or(true)
        {
            if let Some(value) = &other.borrower_name {
                if !value.trim().is_empty() {
                    self.borrower_name = Some(value.clone());
                    self.borrower_confidence = other.borrower_confidence;
                }
            }
        }

        merge_field!(principal_amount);
        merge_field!(outstanding_balance);
        merge_field!(interest_rate);
        merge_field!(deal_status);
        merge_field!(originated_at);
        merge_field!(maturity_date);
        merge_field!(custom_deal_id);
        merge_field!(title);
        merge_field!(description);
        merge_field!(industry);
        merge_field!(asset_class);
        merge_field!(region);
        merge_field!(risk_level);
        merge_field!(payment_frequency);
        merge_field!(collateral_type);
        merge_field!(collateral_value);
        merge_field!(ltv_ratio);
        merge_field!(dscr);
        merge_field!(credit_score);

        // Merge warnings, avoiding duplicates
        for warning in &other.extraction_warnings {
            if !self.extraction_warnings.contains(warning) {
                self.extraction_warnings.push(warning.clone());
            }
        }

        // For confidence, take the higher value
        if let Some(other_conf) = other.confidence {
            self.confidence = Some(self.confidence.unwrap_or(0.0).max(other_conf));
        }
    }

    /// Check if extraction requires human review based on confidence levels
    pub fn requires_human_review(&self) -> bool {
        self.originator_confidence == ConfidenceLevel::Ambiguous
            || self.originator_confidence == ConfidenceLevel::Low
            || self.investor_confidence == ConfidenceLevel::Ambiguous
            || self.investor_confidence == ConfidenceLevel::Low
            || self.borrower_confidence == ConfidenceLevel::Ambiguous
            || self.borrower_confidence == ConfidenceLevel::Low
            || !self.extraction_warnings.is_empty()
    }

    /// Add a warning message to the extraction
    pub fn add_warning(&mut self, warning: String) {
        if !self.extraction_warnings.contains(&warning) {
            self.extraction_warnings.push(warning);
        }
    }
}

/// Response containing extracted deal information for user review
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DealPreviewResponse {
    /// Document ID that this deal was extracted from
    pub document_id: Uuid,

    /// Extracted deal information
    pub deal: DealExtractionResult,

    /// Document type (e.g., "Credit Agreement", "Fee Letter")
    pub document_type: Option<String>,

    /// Extraction timestamp
    pub extracted_at: DateTime<Utc>,

    /// Whether this extraction requires human review due to low confidence or ambiguity
    pub requires_human_review: bool,

    /// Any warnings or notes about the extraction
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<Vec<String>>,
}

/// Request to confirm and create a deal from extracted information
/// Allows user to edit extracted values before final submission
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmDealRequest {
    /// Edited/confirmed deal information
    pub deal: DealExtractionResult,

    /// Whether to automatically create companies if they don't exist
    #[serde(default = "default_true")]
    pub auto_create_companies: bool,

    /// Borrower UUID if user wants to override name lookup
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower_id_override: Option<Uuid>,

    /// Originator UUID if user wants to override name lookup
    #[serde(skip_serializing_if = "Option::is_none")]
    pub originator_id_override: Option<Uuid>,

    /// Investor UUID if user wants to override name lookup
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_id_override: Option<Uuid>,
}

fn default_true() -> bool {
    true
}

/// Response after confirming and creating a deal
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfirmDealResponse {
    /// Whether the deal was successfully created
    pub success: bool,

    /// Created loan tape record ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_id: Option<Uuid>,

    /// Borrower company ID (created or looked up)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub borrower_id: Option<Uuid>,

    /// Originator company ID (created or looked up)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub originator_id: Option<Uuid>,

    /// Investor company ID (created or looked up)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub investor_id: Option<Uuid>,

    /// Any errors or validation messages
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<Vec<String>>,

    /// Any warnings
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<String>>,
}

/// Stored deal extraction in database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredDealExtraction {
    /// Document ID
    pub document_id: Uuid,

    /// Extracted deal data
    pub deal: DealExtractionResult,

    /// Extraction timestamp
    pub extracted_at: DateTime<Utc>,

    /// Whether this extraction has been confirmed and converted to a loan tape
    pub confirmed: bool,

    /// Resulting loan tape ID (if confirmed)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_id: Option<Uuid>,
}
