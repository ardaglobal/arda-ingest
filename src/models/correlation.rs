#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Association status tracking the lifecycle of a document-to-loan-tape match
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssociationStatus {
    /// AI-suggested match, awaiting user review
    Suggested,
    /// User has confirmed this match
    Confirmed,
    /// User has rejected this match
    Rejected,
    /// Manually created by user without AI suggestion
    ManuallyCreated,
}

impl Default for AssociationStatus {
    fn default() -> Self {
        Self::Suggested
    }
}

/// Association type categorizing how the document relates to the loan tape entry
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssociationType {
    /// Primary loan documentation (Credit Agreement, Loan Agreement)
    CreditAgreement,
    /// Fee letter or fee schedule
    FeeLetter,
    /// Security agreement or collateral documentation
    SecurityAgreement,
    /// Guarantee or guaranty agreement
    Guaranty,
    /// Assignment or participation agreement
    Assignment,
    /// Supporting or miscellaneous document
    Supporting,
    /// Unknown or unclassified document type
    Unknown,
}

impl Default for AssociationType {
    fn default() -> Self {
        Self::Unknown
    }
}

/// Severity level for data differences between document and loan tape
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DifferenceSeverity {
    /// Minor difference, unlikely to be significant (e.g., rounding)
    Minor,
    /// Moderate difference, may require attention (e.g., 5-10% variance)
    Moderate,
    /// Major difference, likely requires investigation (e.g., >10% variance, different parties)
    Major,
}

/// Confidence level for match quality
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatchConfidence {
    /// High confidence match (score >= 0.75)
    High,
    /// Medium confidence match (score >= 0.50)
    Medium,
    /// Low confidence match (score < 0.50)
    Low,
}

impl MatchConfidence {
    /// Determine confidence level from numeric score
    pub fn from_score(score: f32) -> Self {
        if score >= 0.75 {
            Self::High
        } else if score >= 0.50 {
            Self::Medium
        } else {
            Self::Low
        }
    }
}

/// Individual matching signal contributing to overall match confidence
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MatchingSignal {
    /// Type of signal (e.g., "deal_id", "borrower_name", "principal_amount")
    pub signal_type: String,

    /// Value from the document extraction
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_value: Option<String>,

    /// Value from the loan tape entry
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_value: Option<String>,

    /// Similarity score for this signal (0.0 - 1.0)
    pub similarity: f32,

    /// Weight of this signal in overall scoring (0.0 - 1.0)
    pub weight: f32,

    /// Explanation of how this signal was calculated
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
}

impl MatchingSignal {
    /// Create a new matching signal
    pub fn new(
        signal_type: impl Into<String>,
        document_value: Option<String>,
        loan_tape_value: Option<String>,
        similarity: f32,
        weight: f32,
    ) -> Self {
        Self {
            signal_type: signal_type.into(),
            document_value,
            loan_tape_value,
            similarity: similarity.clamp(0.0, 1.0),
            weight: weight.clamp(0.0, 1.0),
            explanation: None,
        }
    }

    /// Add an explanation to this signal
    pub fn with_explanation(mut self, explanation: impl Into<String>) -> Self {
        self.explanation = Some(explanation.into());
        self
    }

    /// Calculate weighted contribution to overall score
    pub fn weighted_score(&self) -> f32 {
        self.similarity * self.weight
    }
}

/// Data difference flagged between document extraction and loan tape entry
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DataDifference {
    /// Field name where difference was detected
    pub field_name: String,

    /// Value extracted from document
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_value: Option<String>,

    /// Value from loan tape entry
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_value: Option<String>,

    /// Severity of this difference
    pub severity: DifferenceSeverity,

    /// Human-readable explanation of the difference
    pub explanation: String,

    /// Percentage difference (for numeric fields)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub percentage_diff: Option<f32>,
}

impl DataDifference {
    /// Create a new data difference
    pub fn new(
        field_name: impl Into<String>,
        document_value: Option<String>,
        loan_tape_value: Option<String>,
        severity: DifferenceSeverity,
        explanation: impl Into<String>,
    ) -> Self {
        Self {
            field_name: field_name.into(),
            document_value,
            loan_tape_value,
            severity,
            explanation: explanation.into(),
            percentage_diff: None,
        }
    }

    /// Add percentage difference (for numeric fields)
    pub fn with_percentage(mut self, percentage: f32) -> Self {
        self.percentage_diff = Some(percentage);
        self
    }
}

/// Association linking a document to a loan tape entry with match metadata
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DocumentLoanTapeAssociation {
    /// Unique association ID
    pub id: Uuid,

    /// Document ID being associated
    pub document_id: Uuid,

    /// Loan tape entry ID being associated
    pub loan_tape_entry_id: Uuid,

    /// User ID who owns this association
    pub user_id: String,

    /// Type of document/association
    #[serde(default)]
    pub association_type: AssociationType,

    /// Overall confidence score (0.0 - 1.0)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_score: Option<f32>,

    /// Confidence level derived from score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_level: Option<MatchConfidence>,

    /// Individual matching signals that contributed to this match
    #[serde(default)]
    pub matching_signals: Vec<MatchingSignal>,

    /// Current status of this association
    #[serde(default)]
    pub status: AssociationStatus,

    /// Data differences flagged for user review
    #[serde(default)]
    pub data_differences: Vec<DataDifference>,

    /// User ID who confirmed or rejected this match
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed_by: Option<String>,

    /// Additional notes or comments
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,

    /// Timestamp when association was created
    pub created_at: DateTime<Utc>,

    /// Timestamp when association was last updated
    pub updated_at: DateTime<Utc>,

    /// Timestamp when user confirmed/rejected (if applicable)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmed_at: Option<DateTime<Utc>>,
}

impl DocumentLoanTapeAssociation {
    /// Create a new suggested association from matching
    pub fn new_suggested(
        document_id: Uuid,
        loan_tape_entry_id: Uuid,
        user_id: impl Into<String>,
        confidence_score: f32,
        matching_signals: Vec<MatchingSignal>,
        data_differences: Vec<DataDifference>,
    ) -> Self {
        let now = Utc::now();
        let confidence_level = MatchConfidence::from_score(confidence_score);

        Self {
            id: Uuid::new_v4(),
            document_id,
            loan_tape_entry_id,
            user_id: user_id.into(),
            association_type: AssociationType::default(),
            confidence_score: Some(confidence_score),
            confidence_level: Some(confidence_level),
            matching_signals,
            status: AssociationStatus::Suggested,
            data_differences,
            confirmed_by: None,
            notes: None,
            created_at: now,
            updated_at: now,
            confirmed_at: None,
        }
    }

    /// Create a new manual association (user-created)
    pub fn new_manual(
        document_id: Uuid,
        loan_tape_entry_id: Uuid,
        user_id: impl Into<String>,
        association_type: AssociationType,
    ) -> Self {
        let now = Utc::now();
        let user_id_str = user_id.into();

        Self {
            id: Uuid::new_v4(),
            document_id,
            loan_tape_entry_id,
            user_id: user_id_str.clone(),
            association_type,
            confidence_score: None,
            confidence_level: None,
            matching_signals: Vec::new(),
            status: AssociationStatus::ManuallyCreated,
            data_differences: Vec::new(),
            confirmed_by: Some(user_id_str),
            notes: None,
            created_at: now,
            updated_at: now,
            confirmed_at: Some(now),
        }
    }

    /// Confirm this association
    pub fn confirm(&mut self, user_id: impl Into<String>) {
        self.status = AssociationStatus::Confirmed;
        self.confirmed_by = Some(user_id.into());
        self.confirmed_at = Some(Utc::now());
        self.updated_at = Utc::now();
    }

    /// Reject this association
    pub fn reject(&mut self, user_id: impl Into<String>) {
        self.status = AssociationStatus::Rejected;
        self.confirmed_by = Some(user_id.into());
        self.confirmed_at = Some(Utc::now());
        self.updated_at = Utc::now();
    }

    /// Check if this association is confirmed
    pub fn is_confirmed(&self) -> bool {
        matches!(
            self.status,
            AssociationStatus::Confirmed | AssociationStatus::ManuallyCreated
        )
    }

    /// Check if this association has major data differences
    pub fn has_major_differences(&self) -> bool {
        self.data_differences
            .iter()
            .any(|diff| diff.severity == DifferenceSeverity::Major)
    }

    /// Get total weighted match score from all signals
    pub fn calculate_total_score(&self) -> f32 {
        self.matching_signals
            .iter()
            .map(|signal| signal.weighted_score())
            .sum()
    }
}

/// Request to create a manual association
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct CreateManualAssociationRequest {
    /// Document ID to associate
    pub document_id: Uuid,

    /// Loan tape entry ID to associate
    pub loan_tape_entry_id: Uuid,

    /// Type of association
    #[serde(default)]
    pub association_type: AssociationType,

    /// Optional notes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// Request to get match suggestions
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct GetMatchSuggestionsRequest {
    /// Document IDs to get suggestions for
    pub document_ids: Vec<Uuid>,

    /// Optional: filter to specific loan tape document
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_document_id: Option<Uuid>,

    /// Minimum confidence threshold (default: 0.50)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_confidence: Option<f32>,
}

/// Response containing match suggestions for a document
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct DocumentMatchSuggestions {
    /// Document ID
    pub document_id: Uuid,

    /// List of suggested matches, ordered by confidence (highest first)
    pub suggestions: Vec<DocumentLoanTapeAssociation>,

    /// Number of suggestions returned
    pub suggestion_count: usize,

    /// Whether any high-confidence matches exist
    pub has_high_confidence_match: bool,
}

/// Response for batch match suggestions
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct MatchSuggestionsResponse {
    /// Suggestions for each document
    pub documents: Vec<DocumentMatchSuggestions>,

    /// Total documents processed
    pub total_documents: usize,

    /// Total suggestions generated
    pub total_suggestions: usize,
}

/// Response after confirming or rejecting an association
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct AssociationActionResponse {
    /// Whether the action was successful
    pub success: bool,

    /// Updated association
    #[serde(skip_serializing_if = "Option::is_none")]
    pub association: Option<DocumentLoanTapeAssociation>,

    /// Any error message
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Query parameters for listing associations
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::IntoParams)]
pub struct ListAssociationsQuery {
    /// Filter by document ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<Uuid>,

    /// Filter by loan tape entry ID
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loan_tape_entry_id: Option<Uuid>,

    /// Filter by status
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<AssociationStatus>,

    /// Pagination: limit
    #[serde(default = "default_limit")]
    pub limit: usize,

    /// Pagination: offset
    #[serde(default)]
    pub offset: usize,
}

fn default_limit() -> usize {
    50
}

/// Response for listing associations
#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ListAssociationsResponse {
    /// List of associations
    pub associations: Vec<DocumentLoanTapeAssociation>,

    /// Total count (before pagination)
    pub total: usize,

    /// Limit used
    pub limit: usize,

    /// Offset used
    pub offset: usize,
}
