use serde::{Deserialize, Serialize};
use std::str::FromStr;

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

impl FromStr for DocumentType {
    type Err = String;

    /// Convert from string representation (supports both snake_case and human-readable formats)
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let normalized = s.to_lowercase().replace(" ", "_");
        match normalized.as_str() {
            "credit_agreement" | "creditagreement" | "loan_agreement" => {
                Ok(Self::CreditAgreement)
            }
            "fee_letter" | "feeletter" => Ok(Self::FeeLetter),
            "security_agreement" | "securityagreement" => Ok(Self::SecurityAgreement),
            "guaranty" => Ok(Self::Guaranty),
            "assignment" | "assignment_agreement" | "assignment_&_assumption_agreement" => {
                Ok(Self::Assignment)
            }
            "participation" | "participation_agreement" => Ok(Self::Participation),
            "legal_opinion" | "legalopinion" => Ok(Self::LegalOpinion),
            "generic" | "" => Ok(Self::Generic),
            // Handle common variations
            "amendment" | "letter_agreement" => Ok(Self::Generic),
            _ => Err(format!("Unknown document type: {}", s)),
        }
    }
}
