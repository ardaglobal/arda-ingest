use crate::models::document_types::DocumentType;
use tracing::debug;

/// Confidence level for document classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassificationConfidence {
    /// Explicit title match in OCR text (e.g., "CREDIT AGREEMENT" in first page)
    High,
    /// Filename pattern match (e.g., "*credit*agreement*.pdf")
    Medium,
    /// Heuristic match based on keywords
    Low,
    /// No clear signals - defaults to Generic
    Unknown,
}

/// Result of document type classification
#[derive(Debug, Clone)]
pub struct DocumentClassification {
    /// Classified document type
    pub document_type: DocumentType,
    /// Confidence level of the classification
    pub confidence: ClassificationConfidence,
    /// Signals that triggered the classification (for debugging)
    pub signals: Vec<String>,
}

/// Lightweight document type classifier
///
/// Classifies documents based on filename patterns and OCR preview text
/// to determine the appropriate NuMind project ID before extraction.
#[derive(Debug, Clone)]
pub struct DocumentClassifier;

impl DocumentClassifier {
    /// Create a new document classifier
    pub fn new() -> Self {
        Self
    }

    /// Classify document based on filename and OCR preview
    ///
    /// # Arguments
    /// * `filename` - Document filename (e.g., "credit_agreement.pdf")
    /// * `ocr_preview` - First ~2000 characters of OCR text
    ///
    /// # Returns
    /// DocumentClassification with type, confidence, and signals
    pub fn classify(&self, filename: &str, ocr_preview: &str) -> DocumentClassification {
        let mut signals = Vec::new();

        // Step 1: Try OCR text analysis (highest confidence)
        if let Some((doc_type, signal)) = Self::classify_from_ocr_text(ocr_preview) {
            signals.push(signal);
            debug!(
                "Classified as {:?} from OCR text (high confidence)",
                doc_type
            );
            return DocumentClassification {
                document_type: doc_type,
                confidence: ClassificationConfidence::High,
                signals,
            };
        }

        // Step 2: Try filename patterns (medium confidence)
        if let Some((doc_type, signal)) = Self::classify_from_filename(filename) {
            signals.push(signal);
            debug!(
                "Classified as {:?} from filename (medium confidence)",
                doc_type
            );
            return DocumentClassification {
                document_type: doc_type,
                confidence: ClassificationConfidence::Medium,
                signals,
            };
        }

        // Step 3: No clear signals - default to Generic
        signals.push("No clear signals found".to_string());
        debug!("No classification signals found, defaulting to Generic");
        DocumentClassification {
            document_type: DocumentType::Generic,
            confidence: ClassificationConfidence::Unknown,
            signals,
        }
    }

    /// Classify from OCR text (high confidence)
    fn classify_from_ocr_text(ocr_text: &str) -> Option<(DocumentType, String)> {
        let text_upper = ocr_text.to_uppercase();

        // Look for explicit document type declarations in the text
        // These are usually in the title or first section

        if text_upper.contains("CREDIT AGREEMENT") || text_upper.contains("LOAN AGREEMENT") {
            return Some((
                DocumentType::CreditAgreement,
                "Found 'CREDIT AGREEMENT' in OCR text".to_string(),
            ));
        }

        if text_upper.contains("FEE LETTER") {
            return Some((
                DocumentType::FeeLetter,
                "Found 'FEE LETTER' in OCR text".to_string(),
            ));
        }

        if text_upper.contains("SECURITY AGREEMENT")
            || text_upper.contains("PLEDGE AGREEMENT")
            || text_upper.contains("COLLATERAL AGREEMENT")
        {
            return Some((
                DocumentType::SecurityAgreement,
                "Found 'SECURITY AGREEMENT' in OCR text".to_string(),
            ));
        }

        if text_upper.contains("GUARANTY AGREEMENT") || text_upper.contains("GUARANTEE AGREEMENT") {
            return Some((
                DocumentType::Guaranty,
                "Found 'GUARANTY AGREEMENT' in OCR text".to_string(),
            ));
        }

        if text_upper.contains("ASSIGNMENT AND ASSUMPTION")
            || text_upper.contains("ASSIGNMENT AGREEMENT")
        {
            return Some((
                DocumentType::Assignment,
                "Found 'ASSIGNMENT AND ASSUMPTION' in OCR text".to_string(),
            ));
        }

        if text_upper.contains("PARTICIPATION AGREEMENT") {
            return Some((
                DocumentType::Participation,
                "Found 'PARTICIPATION AGREEMENT' in OCR text".to_string(),
            ));
        }

        if text_upper.contains("LEGAL OPINION") || text_upper.contains("OPINION LETTER") {
            return Some((
                DocumentType::LegalOpinion,
                "Found 'LEGAL OPINION' in OCR text".to_string(),
            ));
        }

        None
    }

    /// Classify from filename patterns (medium confidence)
    fn classify_from_filename(filename: &str) -> Option<(DocumentType, String)> {
        let filename_lower = filename.to_lowercase();

        // Credit Agreement patterns
        if (filename_lower.contains("credit") && filename_lower.contains("agreement"))
            || filename_lower.contains("loan")
        {
            return Some((
                DocumentType::CreditAgreement,
                format!("Filename matches credit agreement pattern: {}", filename),
            ));
        }

        // Fee Letter patterns
        if filename_lower.contains("fee") && filename_lower.contains("letter") {
            return Some((
                DocumentType::FeeLetter,
                format!("Filename matches fee letter pattern: {}", filename),
            ));
        }

        // Security Agreement patterns
        if (filename_lower.contains("security") || filename_lower.contains("collateral"))
            && filename_lower.contains("agreement")
        {
            return Some((
                DocumentType::SecurityAgreement,
                format!("Filename matches security agreement pattern: {}", filename),
            ));
        }

        // Guaranty patterns
        if filename_lower.contains("guaranty") || filename_lower.contains("guarantee") {
            return Some((
                DocumentType::Guaranty,
                format!("Filename matches guaranty pattern: {}", filename),
            ));
        }

        // Assignment patterns
        if filename_lower.contains("assignment") {
            return Some((
                DocumentType::Assignment,
                format!("Filename matches assignment pattern: {}", filename),
            ));
        }

        // Participation patterns
        if filename_lower.contains("participation") {
            return Some((
                DocumentType::Participation,
                format!("Filename matches participation pattern: {}", filename),
            ));
        }

        // Legal Opinion patterns
        if filename_lower.contains("opinion") || filename_lower.contains("legal opinion") {
            return Some((
                DocumentType::LegalOpinion,
                format!("Filename matches legal opinion pattern: {}", filename),
            ));
        }

        None
    }
}

impl Default for DocumentClassifier {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_credit_agreement_from_ocr() {
        let classifier = DocumentClassifier::new();
        let ocr_text = "CREDIT AGREEMENT\nThis Credit Agreement dated...";
        let result = classifier.classify("document.pdf", ocr_text);

        assert_eq!(result.document_type, DocumentType::CreditAgreement);
        assert_eq!(result.confidence, ClassificationConfidence::High);
    }

    #[test]
    fn test_classify_credit_agreement_from_filename() {
        let classifier = DocumentClassifier::new();
        let result = classifier.classify("credit_agreement_2024.pdf", "Some random text");

        assert_eq!(result.document_type, DocumentType::CreditAgreement);
        assert_eq!(result.confidence, ClassificationConfidence::Medium);
    }

    #[test]
    fn test_classify_security_agreement() {
        let classifier = DocumentClassifier::new();
        let ocr_text = "SECURITY AGREEMENT\nThis Security Agreement...";
        let result = classifier.classify("doc.pdf", ocr_text);

        assert_eq!(result.document_type, DocumentType::SecurityAgreement);
        assert_eq!(result.confidence, ClassificationConfidence::High);
    }

    #[test]
    fn test_classify_collateral_from_filename() {
        let classifier = DocumentClassifier::new();
        let result = classifier.classify("collateral_agreement.pdf", "");

        assert_eq!(result.document_type, DocumentType::SecurityAgreement);
        assert_eq!(result.confidence, ClassificationConfidence::Medium);
    }

    #[test]
    fn test_classify_unknown_document() {
        let classifier = DocumentClassifier::new();
        let result = classifier.classify("random_doc.pdf", "Some text without keywords");

        assert_eq!(result.document_type, DocumentType::Generic);
        assert_eq!(result.confidence, ClassificationConfidence::Unknown);
    }

    #[test]
    fn test_classify_fee_letter() {
        let classifier = DocumentClassifier::new();
        let ocr_text = "FEE LETTER\nDated as of...";
        let result = classifier.classify("fee_letter.pdf", ocr_text);

        assert_eq!(result.document_type, DocumentType::FeeLetter);
        assert_eq!(result.confidence, ClassificationConfidence::High);
    }

    #[test]
    fn test_ocr_takes_precedence_over_filename() {
        let classifier = DocumentClassifier::new();
        // Filename says credit agreement, but OCR says fee letter
        let ocr_text = "FEE LETTER\nThis fee letter...";
        let result = classifier.classify("credit_agreement.pdf", ocr_text);

        // OCR should win (high confidence beats medium)
        assert_eq!(result.document_type, DocumentType::FeeLetter);
        assert_eq!(result.confidence, ClassificationConfidence::High);
    }
}
