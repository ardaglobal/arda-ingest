use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::field_mapping::FieldMappingSuggestion;

// ============================================================================
// DOCUMENT TYPE CLASSIFICATION
// ============================================================================

/// Document type classification
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, utoipa::ToSchema)]
#[serde(rename_all = "PascalCase")]
pub enum DocumentType {
    CreditAgreement,
    FeeLetter,
    SecurityAgreement,
    Guaranty,
    Assignment,
    Participation,
    LegalOpinion,
    Generic,
}

impl std::str::FromStr for DocumentType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "credit agreement" | "credit_agreement" | "creditagreement" => {
                Ok(DocumentType::CreditAgreement)
            }
            "fee letter" | "fee_letter" | "feeletter" => Ok(DocumentType::FeeLetter),
            "security agreement" | "security_agreement" | "securityagreement" => {
                Ok(DocumentType::SecurityAgreement)
            }
            "guaranty" | "guarantee" => Ok(DocumentType::Guaranty),
            "assignment" => Ok(DocumentType::Assignment),
            "participation" => Ok(DocumentType::Participation),
            "legal opinion" | "legal_opinion" | "legalopinion" => {
                Ok(DocumentType::LegalOpinion)
            }
            "generic" => Ok(DocumentType::Generic),
            _ => Err(format!("Unknown document type: {}", s)),
        }
    }
}

impl std::fmt::Display for DocumentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            DocumentType::CreditAgreement => "Credit Agreement",
            DocumentType::FeeLetter => "Fee Letter",
            DocumentType::SecurityAgreement => "Security Agreement",
            DocumentType::Guaranty => "Guaranty",
            DocumentType::Assignment => "Assignment",
            DocumentType::Participation => "Participation",
            DocumentType::LegalOpinion => "Legal Opinion",
            DocumentType::Generic => "Generic",
        };
        write!(f, "{}", s)
    }
}

// ============================================================================
// DOCUMENT UPLOAD STATUS & RESPONSES
// ============================================================================

/// Document upload status
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum DocumentStatus {
    /// Document accepted and upload in progress
    Uploading,
    /// Document successfully uploaded to S3
    Uploaded,
    /// Upload failed
    Failed,
    /// CSV document awaiting field mapping confirmation
    PendingMappingConfirmation,
}

/// Document metadata returned after upload acceptance
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DocumentResponse {
    /// Unique document identifier
    pub id: Uuid,
    /// Current upload status
    pub status: DocumentStatus,
    /// S3 object key where the document will be stored
    pub s3_key: String,
    /// Original filename
    pub filename: String,
    /// File size in bytes
    pub size_bytes: u64,
    /// MIME content type
    pub content_type: String,
    /// Upload acceptance timestamp
    pub created_at: DateTime<Utc>,
    /// Field mapping suggestions for CSV files (only present if confirmation needed)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_mapping_suggestions: Option<CsvMappingSuggestions>,
}

/// CSV field mapping suggestions requiring user confirmation
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CsvMappingSuggestions {
    /// Total number of columns in the CSV
    pub total_columns: usize,
    /// Mappings from cache (auto-applied, shown for transparency)
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub cached_mappings: Vec<FieldMappingSuggestion>,
    /// High-confidence AI suggestions (≥0.7)
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub suggested_mappings: Vec<FieldMappingSuggestion>,
    /// Low-confidence suggestions requiring review (<0.7)
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub uncertain_mappings: Vec<FieldMappingSuggestion>,
}

/// Internal document metadata for tracking uploads
#[derive(Debug, Clone)]
pub struct DocumentMetadata {
    pub id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub size_bytes: u64,
    pub s3_key: String,
    pub data: Vec<u8>,
}

impl DocumentMetadata {
    pub fn new(filename: String, content_type: String, data: Vec<u8>) -> Self {
        let id = Uuid::new_v4();
        let s3_key = format!("documents/{}/{}", id, filename);

        Self {
            id,
            filename,
            content_type,
            size_bytes: data.len() as u64,
            s3_key,
            data,
        }
    }

    pub fn to_response(&self, status: DocumentStatus) -> DocumentResponse {
        DocumentResponse {
            id: self.id,
            status,
            s3_key: self.s3_key.clone(),
            filename: self.filename.clone(),
            size_bytes: self.size_bytes,
            content_type: self.content_type.clone(),
            created_at: Utc::now(),
            field_mapping_suggestions: None,
        }
    }

    pub fn to_response_with_mappings(
        &self,
        status: DocumentStatus,
        suggestions: CsvMappingSuggestions,
    ) -> DocumentResponse {
        DocumentResponse {
            id: self.id,
            status,
            s3_key: self.s3_key.clone(),
            filename: self.filename.clone(),
            size_bytes: self.size_bytes,
            content_type: self.content_type.clone(),
            created_at: Utc::now(),
            field_mapping_suggestions: Some(suggestions),
        }
    }
}

/// Batch upload response for multiple documents
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BatchUploadResponse {
    /// Total number of documents in the batch
    pub total_documents: usize,
    /// Number of documents successfully accepted for processing
    pub accepted_documents: usize,
    /// Array of individual document responses
    pub documents: Vec<DocumentResponse>,
    /// Batch acceptance timestamp
    pub created_at: DateTime<Utc>,
}

impl BatchUploadResponse {
    pub fn new(documents: Vec<DocumentResponse>) -> Self {
        let total = documents.len();
        Self {
            total_documents: total,
            accepted_documents: total,
            documents,
            created_at: Utc::now(),
        }
    }
}
