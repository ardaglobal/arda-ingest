use crate::{
    error::AppError,
    models::{
        correlation::{
            DataDifference, DifferenceSeverity, DocumentLoanTapeAssociation, MatchingSignal,
        },
        deal_extraction::DealExtractionResult,
        loan_tape::LoanTapeEntry,
    },
    services::document_db::DocumentDbService,
};
use std::sync::Arc;
use tracing::{debug, info};
use uuid::Uuid;

/// Correlation service for matching documents to loan tape entries
#[derive(Clone)]
pub struct CorrelationService {
    document_db: Arc<DocumentDbService>,
}

/// Matching weights for different signals
const WEIGHT_DEAL_ID: f32 = 0.35;
const WEIGHT_BORROWER_NAME: f32 = 0.25;
const WEIGHT_LENDER_NAME: f32 = 0.20;
const WEIGHT_PRINCIPAL_AMOUNT: f32 = 0.15;
const WEIGHT_ORIGINATION_DATE: f32 = 0.05;

/// Confidence thresholds
const THRESHOLD_MEDIUM: f32 = 0.50;

impl CorrelationService {
    /// Create a new correlation service
    pub fn new(document_db: Arc<DocumentDbService>) -> Self {
        Self { document_db }
    }

    /// Generate match suggestions for a document against loan tape entries
    pub async fn suggest_matches(
        &self,
        document_id: &Uuid,
        document_extraction: &DealExtractionResult,
        loan_tape_entries: &[LoanTapeEntry],
        user_id: &str,
        min_confidence: Option<f32>,
    ) -> Result<Vec<DocumentLoanTapeAssociation>, AppError> {
        info!(
            "Generating match suggestions for document {} against {} loan tape entries",
            document_id,
            loan_tape_entries.len()
        );

        let min_conf = min_confidence.unwrap_or(THRESHOLD_MEDIUM);
        let mut suggestions = Vec::new();

        for entry in loan_tape_entries {
            // Calculate match score
            let (confidence_score, matching_signals) =
                self.calculate_match_score(document_extraction, entry);

            // Only suggest matches above threshold
            if confidence_score >= min_conf {
                // Detect data differences
                let data_differences = self.detect_data_differences(document_extraction, entry);

                // Create association
                let association = DocumentLoanTapeAssociation::new_suggested(
                    *document_id,
                    entry.id,
                    user_id,
                    confidence_score,
                    matching_signals,
                    data_differences,
                );

                debug!(
                    "Match found: document {} <-> entry {} (score: {:.2}, confidence: {:?})",
                    document_id, entry.id, confidence_score, association.confidence_level
                );

                suggestions.push(association);
            }
        }

        // Sort by confidence score (highest first)
        suggestions.sort_by(|a, b| {
            let score_a = a.confidence_score.unwrap_or(0.0);
            let score_b = b.confidence_score.unwrap_or(0.0);
            score_b
                .partial_cmp(&score_a)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        info!(
            "Generated {} match suggestions for document {} (min confidence: {:.2})",
            suggestions.len(),
            document_id,
            min_conf
        );

        Ok(suggestions)
    }

    /// Calculate weighted match score between document and loan tape entry
    fn calculate_match_score(
        &self,
        doc: &DealExtractionResult,
        entry: &LoanTapeEntry,
    ) -> (f32, Vec<MatchingSignal>) {
        let mut signals = Vec::new();
        let mut total_weight_used = 0.0;

        // Signal 1: Deal/Loan ID match
        if let Some(doc_deal_id) = &doc.custom_deal_id {
            if let Some(entry_deal_id) = &entry.data.deal_id {
                let similarity = self.compare_deal_ids(doc_deal_id, entry_deal_id);
                let signal = MatchingSignal::new(
                    "deal_id",
                    Some(doc_deal_id.clone()),
                    Some(entry_deal_id.clone()),
                    similarity,
                    WEIGHT_DEAL_ID,
                )
                .with_explanation(format!("Deal ID match: {:.1}%", similarity * 100.0));
                signals.push(signal);
                total_weight_used += WEIGHT_DEAL_ID;
            }
        }

        // Signal 2: Borrower name match
        if let Some(doc_borrower) = &doc.borrower_name {
            if let Some(entry_borrower) = &entry.data.borrower_name {
                let similarity = self.compare_names(doc_borrower, entry_borrower);
                let signal = MatchingSignal::new(
                    "borrower_name",
                    Some(doc_borrower.clone()),
                    Some(entry_borrower.clone()),
                    similarity,
                    WEIGHT_BORROWER_NAME,
                )
                .with_explanation(format!(
                    "Borrower name similarity: {:.1}%",
                    similarity * 100.0
                ));
                signals.push(signal);
                total_weight_used += WEIGHT_BORROWER_NAME;
            }
        }

        // Signal 3: Lender/Originator name match
        if let Some(doc_originator) = &doc.originator_name {
            if let Some(entry_lender) = &entry.data.lender_name {
                let similarity = self.compare_names(doc_originator, entry_lender);
                let signal = MatchingSignal::new(
                    "lender_name",
                    Some(doc_originator.clone()),
                    Some(entry_lender.clone()),
                    similarity,
                    WEIGHT_LENDER_NAME,
                )
                .with_explanation(format!(
                    "Lender name similarity: {:.1}%",
                    similarity * 100.0
                ));
                signals.push(signal);
                total_weight_used += WEIGHT_LENDER_NAME;
            }
        }

        // Signal 4: Principal amount match
        if let Some(doc_amount) = &doc.principal_amount {
            if let Some(entry_amount) = &entry.data.principal_amount {
                let similarity = self.compare_amounts(doc_amount, entry_amount);
                let signal = MatchingSignal::new(
                    "principal_amount",
                    Some(doc_amount.clone()),
                    Some(entry_amount.clone()),
                    similarity,
                    WEIGHT_PRINCIPAL_AMOUNT,
                )
                .with_explanation(format!("Amount similarity: {:.1}%", similarity * 100.0));
                signals.push(signal);
                total_weight_used += WEIGHT_PRINCIPAL_AMOUNT;
            }
        }

        // Signal 5: Origination date match
        if let Some(doc_date) = &doc.originated_at {
            if let Some(entry_date) = &entry.data.origination_date {
                let similarity = self.compare_dates(doc_date, entry_date);
                let signal = MatchingSignal::new(
                    "origination_date",
                    Some(doc_date.clone()),
                    Some(entry_date.clone()),
                    similarity,
                    WEIGHT_ORIGINATION_DATE,
                )
                .with_explanation(format!("Date similarity: {:.1}%", similarity * 100.0));
                signals.push(signal);
                total_weight_used += WEIGHT_ORIGINATION_DATE;
            }
        }

        // Calculate weighted score
        let raw_score: f32 = signals.iter().map(|s| s.weighted_score()).sum();

        // Normalize by total weight used (in case some signals were missing)
        let normalized_score = if total_weight_used > 0.0 {
            raw_score / total_weight_used
        } else {
            0.0
        };

        (normalized_score.clamp(0.0, 1.0), signals)
    }

    /// Compare deal IDs for similarity
    fn compare_deal_ids(&self, id1: &str, id2: &str) -> f32 {
        let id1_norm = id1.trim().to_lowercase();
        let id2_norm = id2.trim().to_lowercase();

        if id1_norm == id2_norm {
            1.0 // Exact match
        } else if id1_norm.contains(&id2_norm) || id2_norm.contains(&id1_norm) {
            0.7 // Substring match
        } else {
            // Use Levenshtein distance
            let distance = strsim::levenshtein(&id1_norm, &id2_norm);
            let max_len = id1_norm.len().max(id2_norm.len());
            if max_len == 0 {
                0.0
            } else {
                1.0 - (distance as f32 / max_len as f32)
            }
        }
    }

    /// Compare company names using fuzzy matching
    fn compare_names(&self, name1: &str, name2: &str) -> f32 {
        let name1_norm = self.normalize_company_name(name1);
        let name2_norm = self.normalize_company_name(name2);

        if name1_norm == name2_norm {
            1.0 // Exact match after normalization
        } else {
            // Use Jaro-Winkler similarity (better for names)
            strsim::jaro_winkler(&name1_norm, &name2_norm) as f32
        }
    }

    /// Normalize company name for comparison
    fn normalize_company_name(&self, name: &str) -> String {
        name.trim()
            .to_lowercase()
            .replace("inc.", "")
            .replace("inc", "")
            .replace("llc", "")
            .replace("ltd", "")
            .replace("corp", "")
            .replace("corporation", "")
            .replace(",", "")
            .replace(".", "")
            .trim()
            .to_string()
    }

    /// Compare financial amounts
    fn compare_amounts(&self, amount1_str: &str, amount2_str: &str) -> f32 {
        // Parse amounts (handle $, commas, etc.)
        let amount1 = match self.parse_amount(amount1_str) {
            Some(a) => a,
            None => return 0.0,
        };

        let amount2 = match self.parse_amount(amount2_str) {
            Some(a) => a,
            None => return 0.0,
        };

        // Calculate percentage difference
        let diff = (amount1 - amount2).abs();
        let avg = (amount1 + amount2) / 2.0;

        if avg == 0.0 {
            return if diff == 0.0 { 1.0 } else { 0.0 };
        }

        let percent_diff = diff / avg;

        // Score based on tolerance thresholds
        if percent_diff <= 0.01 {
            1.0 // Within 1%
        } else if percent_diff <= 0.05 {
            0.8 // Within 5%
        } else if percent_diff <= 0.10 {
            0.5 // Within 10%
        } else {
            0.0 // Beyond 10%
        }
    }

    /// Parse amount string to f64
    fn parse_amount(&self, amount_str: &str) -> Option<f64> {
        let cleaned = amount_str
            .trim()
            .replace("$", "")
            .replace(",", "")
            .replace(" ", "");

        // Handle suffixes like M, K, B
        if cleaned.ends_with('M') || cleaned.ends_with('m') {
            let num_part = &cleaned[..cleaned.len() - 1];
            num_part.parse::<f64>().ok().map(|n| n * 1_000_000.0)
        } else if cleaned.ends_with('K') || cleaned.ends_with('k') {
            let num_part = &cleaned[..cleaned.len() - 1];
            num_part.parse::<f64>().ok().map(|n| n * 1_000.0)
        } else if cleaned.ends_with('B') || cleaned.ends_with('b') {
            let num_part = &cleaned[..cleaned.len() - 1];
            num_part.parse::<f64>().ok().map(|n| n * 1_000_000_000.0)
        } else {
            cleaned.parse::<f64>().ok()
        }
    }

    /// Compare dates for similarity
    fn compare_dates(&self, date1_str: &str, date2_str: &str) -> f32 {
        // Try to parse dates and calculate day difference
        // For now, simplified: exact match = 1.0, else use string similarity
        let date1_norm = date1_str.trim().to_lowercase();
        let date2_norm = date2_str.trim().to_lowercase();

        if date1_norm == date2_norm {
            1.0
        } else {
            // Could implement more sophisticated date parsing/comparison
            // For now, use string similarity as fallback
            0.3
        }
    }

    /// Detect data differences between document and loan tape entry
    fn detect_data_differences(
        &self,
        doc: &DealExtractionResult,
        entry: &LoanTapeEntry,
    ) -> Vec<DataDifference> {
        let mut differences = Vec::new();

        // Compare principal amounts
        if let (Some(doc_amount), Some(entry_amount)) =
            (&doc.principal_amount, &entry.data.principal_amount)
        {
            if let (Some(doc_val), Some(entry_val)) = (
                self.parse_amount(doc_amount),
                self.parse_amount(entry_amount),
            ) {
                if doc_val != entry_val {
                    let percent_diff = ((doc_val - entry_val).abs() / entry_val * 100.0).round();
                    let severity = if percent_diff > 10.0 {
                        DifferenceSeverity::Major
                    } else if percent_diff > 5.0 {
                        DifferenceSeverity::Moderate
                    } else {
                        DifferenceSeverity::Minor
                    };

                    differences.push(
                        DataDifference::new(
                            "principal_amount",
                            Some(doc_amount.clone()),
                            Some(entry_amount.clone()),
                            severity,
                            format!(
                                "Document amount ({}) differs from loan tape ({}) by {:.1}%",
                                doc_amount, entry_amount, percent_diff
                            ),
                        )
                        .with_percentage(percent_diff as f32),
                    );
                }
            }
        }

        // Compare borrower names
        if let (Some(doc_borrower), Some(entry_borrower)) =
            (&doc.borrower_name, &entry.data.borrower_name)
        {
            let similarity = self.compare_names(doc_borrower, entry_borrower);
            if similarity < 0.9 {
                // Not a close match
                let severity = if similarity < 0.5 {
                    DifferenceSeverity::Major
                } else if similarity < 0.75 {
                    DifferenceSeverity::Moderate
                } else {
                    DifferenceSeverity::Minor
                };

                differences.push(DataDifference::new(
                    "borrower_name",
                    Some(doc_borrower.clone()),
                    Some(entry_borrower.clone()),
                    severity,
                    format!(
                        "Borrower names differ: document has '{}', loan tape has '{}'",
                        doc_borrower, entry_borrower
                    ),
                ));
            }
        }

        // Compare lender/originator names
        if let (Some(doc_lender), Some(entry_lender)) =
            (&doc.originator_name, &entry.data.lender_name)
        {
            let similarity = self.compare_names(doc_lender, entry_lender);
            if similarity < 0.9 {
                let severity = if similarity < 0.5 {
                    DifferenceSeverity::Major
                } else if similarity < 0.75 {
                    DifferenceSeverity::Moderate
                } else {
                    DifferenceSeverity::Minor
                };

                differences.push(DataDifference::new(
                    "lender_name",
                    Some(doc_lender.clone()),
                    Some(entry_lender.clone()),
                    severity,
                    format!(
                        "Lender names differ: document has '{}', loan tape has '{}'",
                        doc_lender, entry_lender
                    ),
                ));
            }
        }

        // Compare interest rates
        if let (Some(doc_rate), Some(entry_rate)) = (&doc.interest_rate, &entry.data.interest_rate)
        {
            if doc_rate.trim().to_lowercase() != entry_rate.trim().to_lowercase() {
                differences.push(DataDifference::new(
                    "interest_rate",
                    Some(doc_rate.clone()),
                    Some(entry_rate.clone()),
                    DifferenceSeverity::Moderate,
                    format!(
                        "Interest rates differ: document has '{}', loan tape has '{}'",
                        doc_rate, entry_rate
                    ),
                ));
            }
        }

        differences
    }

    /// Confirm an association
    pub async fn confirm_association(
        &self,
        association_id: &Uuid,
        user_id: &str,
    ) -> Result<DocumentLoanTapeAssociation, AppError> {
        // Get the association
        let mut association = self
            .document_db
            .get_association(association_id)
            .await?
            .ok_or_else(|| {
                AppError::NotFound(format!("Association {} not found", association_id))
            })?;

        // Confirm it
        association.confirm(user_id);

        // Update in database
        self.document_db.update_association(&association).await?;

        // Update loan tape entry
        if let Ok(Some(mut entry)) = self
            .document_db
            .get_loan_tape_entry(&association.loan_tape_entry_id)
            .await
        {
            entry.add_associated_document(association.document_id);
            entry.confirmed_association_count += 1;
            entry.update_status(crate::models::loan_tape::CorrelationStatus::Confirmed);
            let _ = self.document_db.update_loan_tape_entry(&entry).await;
        }

        info!("Confirmed association {}", association_id);
        Ok(association)
    }

    /// Reject an association
    pub async fn reject_association(
        &self,
        association_id: &Uuid,
        user_id: &str,
    ) -> Result<DocumentLoanTapeAssociation, AppError> {
        // Get the association
        let mut association = self
            .document_db
            .get_association(association_id)
            .await?
            .ok_or_else(|| {
                AppError::NotFound(format!("Association {} not found", association_id))
            })?;

        // Reject it
        association.reject(user_id);

        // Update in database
        self.document_db.update_association(&association).await?;

        info!("Rejected association {}", association_id);
        Ok(association)
    }

    /// Create a manual association
    pub async fn create_manual_association(
        &self,
        document_id: &Uuid,
        loan_tape_entry_id: &Uuid,
        user_id: &str,
        association_type: crate::models::correlation::AssociationType,
    ) -> Result<DocumentLoanTapeAssociation, AppError> {
        // Create manual association
        let association = DocumentLoanTapeAssociation::new_manual(
            *document_id,
            *loan_tape_entry_id,
            user_id,
            association_type,
        );

        // Store in database
        self.document_db.create_association(&association).await?;

        // Update loan tape entry
        if let Ok(Some(mut entry)) = self
            .document_db
            .get_loan_tape_entry(loan_tape_entry_id)
            .await
        {
            entry.add_associated_document(*document_id);
            entry.confirmed_association_count += 1;
            entry.update_status(crate::models::loan_tape::CorrelationStatus::ManuallyAssociated);
            let _ = self.document_db.update_loan_tape_entry(&entry).await;
        }

        info!(
            "Created manual association: {} <-> {}",
            document_id, loan_tape_entry_id
        );
        Ok(association)
    }
}
