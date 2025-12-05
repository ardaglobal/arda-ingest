use serde::{Deserialize, Serialize};

/// Document type classification for ARDA taxonomy
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    /// Core loan agreement
    CreditAgreement,
    /// Fee schedule and payment terms
    FeeLetter,
    /// Collateral security interests
    SecurityAgreement,
    /// Obligation guarantees
    Guaranty,
    /// Loan position transfers
    Assignment,
    /// Economic interest sharing
    Participation,
    /// Legal enforceability opinion
    LegalOpinion,
    /// Fallback for unknown types
    Generic,
}

impl DocumentType {
    /// Convert from string representation (supports both snake_case and human-readable formats)
    pub fn from_str(s: &str) -> Option<Self> {
        let normalized = s.to_lowercase().replace(" ", "_");
        match normalized.as_str() {
            "credit_agreement" | "creditagreement" | "loan_agreement" => {
                Some(Self::CreditAgreement)
            }
            "fee_letter" | "feeletter" => Some(Self::FeeLetter),
            "security_agreement" | "securityagreement" => Some(Self::SecurityAgreement),
            "guaranty" => Some(Self::Guaranty),
            "assignment" | "assignment_agreement" | "assignment_&_assumption_agreement" => {
                Some(Self::Assignment)
            }
            "participation" | "participation_agreement" => Some(Self::Participation),
            "legal_opinion" | "legalopinion" => Some(Self::LegalOpinion),
            "generic" | "" => Some(Self::Generic),
            // Handle common variations
            "amendment" | "letter_agreement" => Some(Self::Generic),
            _ => None,
        }
    }
}
