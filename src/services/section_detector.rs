use regex::Regex;
use tracing::debug;

use crate::models::document_types::DocumentType;

/// A detected section in a document
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct DetectedSection {
    /// Section title/name
    pub title: String,
    /// Section content (text)
    pub content: String,
    /// Section number (if numbered)
    pub number: Option<String>,
    /// Line number where section starts
    pub start_line: usize,
    /// Line number where section ends
    pub end_line: usize,
}

/// Section detector for legal documents
///
/// Detects document sections based on common patterns in legal documents:
/// - Numbered sections (1., 2., etc.)
/// - Article headers (ARTICLE I, ARTICLE II, etc.)
/// - Section headers (SECTION 1.01, etc.)
/// - Plain headers with capitalization
#[derive(Clone)]
#[allow(dead_code)]
pub struct SectionDetector {
    /// Matches: "1. Section Title" or "1.01 Section Title"
    numbered_section: Regex,
    /// Matches: "ARTICLE I - TITLE" or "ARTICLE 1: TITLE"
    article_header: Regex,
    /// Matches: "SECTION 1.01 - Title" or "Section 1.01: Title"
    section_header: Regex,
    /// Matches all caps headers: "DEFINITIONS" or "REPRESENTATIONS AND WARRANTIES"
    all_caps_header: Regex,
}

impl SectionDetector {
    /// Create a new section detector
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self {
            // Matches patterns like "1. Definitions" or "1.01 Definitions"
            numbered_section: Regex::new(
                r"(?m)^(\d+(?:\.\d+)*)\.\s+([A-Z][A-Za-z\s,\-&/()]+)$"
            )
            .unwrap(),
            // Matches "ARTICLE I - DEFINITIONS" or "ARTICLE 1: DEFINITIONS"
            article_header: Regex::new(
                r"(?mi)^ARTICLE\s+([IVX\d]+)\s*[-:–—]\s*([A-Z][A-Za-z\s,\-&/()]+)$"
            )
            .unwrap(),
            // Matches "SECTION 1.01 - Definitions" or "Section 1.01: Definitions"
            section_header: Regex::new(
                r"(?mi)^SECTION\s+(\d+(?:\.\d+)*)\s*[-:–—]\s*([A-Za-z][A-Za-z\s,\-&/()]+)$"
            )
            .unwrap(),
            // Matches all caps headers like "DEFINITIONS" or "REPRESENTATIONS AND WARRANTIES"
            all_caps_header: Regex::new(
                r"(?m)^([A-Z][A-Z\s,\-&/()]{2,})$"
            )
            .unwrap(),
        }
    }

    /// Detect sections in document text
    ///
    /// Returns a vector of detected sections with their content.
    /// Sections are detected based on common legal document formatting patterns.
    #[allow(dead_code)]
    pub fn detect_sections(&self, text: &str, doc_type: DocumentType) -> Vec<DetectedSection> {
        let lines: Vec<&str> = text.lines().collect();
        let mut sections = Vec::new();
        let mut current_section: Option<(String, Option<String>, usize)> = None;

        for (idx, line) in lines.iter().enumerate() {
            let line = line.trim();

            // Skip empty lines
            if line.is_empty() {
                continue;
            }

            // Try to match section headers
            let header_match = self.try_match_header(line);

            if let Some((title, number)) = header_match {
                // Save previous section if exists
                if let Some((prev_title, prev_number, start_line)) = current_section.take() {
                    let content = self.extract_content(&lines, start_line, idx);
                    sections.push(DetectedSection {
                        title: prev_title,
                        content,
                        number: prev_number,
                        start_line,
                        end_line: idx - 1,
                    });
                }

                // Start new section
                current_section = Some((title, number, idx));
            }
        }

        // Don't forget the last section
        if let Some((title, number, start_line)) = current_section {
            let content = self.extract_content(&lines, start_line, lines.len());
            sections.push(DetectedSection {
                title,
                content,
                number,
                start_line,
                end_line: lines.len() - 1,
            });
        }

        debug!(
            "Detected {} sections for document type {:?}",
            sections.len(),
            doc_type
        );

        // Filter sections based on document type expectations
        self.filter_relevant_sections(sections, doc_type)
    }

    /// Try to match a line against all header patterns
    #[allow(dead_code)]
    fn try_match_header(&self, line: &str) -> Option<(String, Option<String>)> {
        // Try numbered section
        if let Some(caps) = self.numbered_section.captures(line) {
            let number = caps.get(1).map(|m| m.as_str().to_string());
            let title = caps.get(2).map(|m| m.as_str().trim().to_string())?;
            return Some((title, number));
        }

        // Try article header
        if let Some(caps) = self.article_header.captures(line) {
            let number = caps.get(1).map(|m| format!("Article {}", m.as_str()));
            let title = caps.get(2).map(|m| m.as_str().trim().to_string())?;
            return Some((title, number));
        }

        // Try section header
        if let Some(caps) = self.section_header.captures(line) {
            let number = caps.get(1).map(|m| format!("Section {}", m.as_str()));
            let title = caps.get(2).map(|m| m.as_str().trim().to_string())?;
            return Some((title, number));
        }

        // Try all caps header (only if it's a reasonable length)
        if let Some(caps) = self.all_caps_header.captures(line) {
            let title = caps.get(1).map(|m| m.as_str().trim().to_string())?;
            // Filter out very short or very long all-caps text (likely not headers)
            if title.len() >= 3 && title.len() <= 100 {
                return Some((title, None));
            }
        }

        None
    }

    /// Extract content between section headers
    #[allow(dead_code)]
    fn extract_content(&self, lines: &[&str], start: usize, end: usize) -> String {
        let content_lines: Vec<String> = lines
            .iter()
            .skip(start + 1) // Skip the header line itself
            .take(end.saturating_sub(start + 1))
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .map(|line| line.to_string())
            .collect();

        content_lines.join("\n")
    }

    /// Filter sections to keep only those relevant to the document type
    #[allow(dead_code)]
    fn filter_relevant_sections(
        &self,
        sections: Vec<DetectedSection>,
        doc_type: DocumentType,
    ) -> Vec<DetectedSection> {
        let expected_keywords = self.get_expected_section_keywords(doc_type);

        sections
            .into_iter()
            .filter(|section| {
                // Keep section if its title contains any expected keyword
                let title_lower = section.title.to_lowercase();
                expected_keywords.iter().any(|keyword| {
                    title_lower.contains(&keyword.to_lowercase())
                })
            })
            .collect()
    }

    /// Get expected section keywords for a document type
    #[allow(dead_code)]
    fn get_expected_section_keywords(&self, doc_type: DocumentType) -> Vec<&'static str> {
        match doc_type {
            DocumentType::CreditAgreement => vec![
                "recital",
                "background",
                "definition",
                "loan",
                "credit",
                "facility",
                "commitment",
                "interest",
                "fee",
                "repayment",
                "prepayment",
                "termination",
                "representation",
                "warrant",
                "covenant",
                "affirmative",
                "negative",
                "default",
                "remedies",
                "enforcement",
                "agent",
                "agency",
                "lender",
                "mechanic",
                "miscellaneous",
                "governing law",
                "notice",
                "amendment",
                "interpretation",
                "rule",
            ],
            DocumentType::Assignment => vec![
                "recital",
                "assignment",
                "interest",
                "assumption",
                "representation",
                "warrant",
                "payment",
                "acknowledgment",
                "consent",
                "agent",
                "miscellaneous",
                "governing law",
                "notice",
            ],
            DocumentType::FeeLetter => vec![
                "recital",
                "reference",
                "definition",
                "upfront",
                "arrangement",
                "fee",
                "commitment",
                "unused",
                "administrative",
                "syndication",
                "payment",
                "mechanic",
                "timing",
                "confidential",
                "disclosure",
                "miscellaneous",
                "governing law",
                "notice",
                "amendment",
            ],
            DocumentType::Guaranty => vec![
                "recital",
                "purpose",
                "guaranty",
                "obligation",
                "representation",
                "warrant",
                "covenant",
                "affirmative",
                "waiver",
                "acknowledgement",
                "default",
                "remedies",
                "termination",
                "reinstatement",
                "miscellaneous",
                "governing law",
                "notice",
                "assignment",
                "jury trial",
            ],
            DocumentType::LegalOpinion => vec![
                "addressee",
                "background",
                "defined term",
                "opinion",
                "statement",
                "authority",
                "enforceability",
                "conflict",
                "consent",
                "assumption",
                "qualification",
                "limitation",
                "governing law",
                "jurisdiction",
                "counsel",
                "signature",
            ],
            DocumentType::Participation => vec![
                "recital",
                "definition",
                "sale",
                "purchase",
                "participation",
                "right",
                "participant",
                "limitation",
                "representation",
                "warrant",
                "payment",
                "administration",
                "covenant",
                "confidential",
                "default",
                "remedies",
                "miscellaneous",
                "governing law",
                "notice",
            ],
            DocumentType::SecurityAgreement => vec![
                "grant",
                "security",
                "interest",
                "collateral",
                "description",
                "representation",
                "warrant",
                "grantor",
                "covenant",
                "maintenance",
                "insurance",
                "assurance",
                "default",
                "remedies",
                "enforcement",
                "perfection",
                "priority",
                "termination",
                "release",
                "miscellaneous",
                "governing law",
                "notice",
                "successor",
            ],
            DocumentType::Generic => vec![
                // For generic documents, be more permissive
                "recital",
                "definition",
                "representation",
                "warrant",
                "covenant",
                "default",
                "miscellaneous",
                "governing law",
            ],
        }
    }

    /// Get human-readable section summary for logging
    #[allow(dead_code)]
    pub fn summarize_sections(sections: &[DetectedSection]) -> String {
        sections
            .iter()
            .map(|s| {
                format!(
                    "- {} (lines {}-{}, {} chars)",
                    s.title,
                    s.start_line,
                    s.end_line,
                    s.content.len()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl Default for SectionDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_numbered_section_detection() {
        let detector = SectionDetector::new();
        let text = r#"
1. Definitions

For purposes of this Agreement, the following terms shall have the meanings set forth below.

2. Representations and Warranties

The Borrower represents and warrants that...
"#;

        let sections = detector.detect_sections(text, DocumentType::CreditAgreement);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "Definitions");
        assert_eq!(sections[0].number, Some("1".to_string()));
        assert_eq!(sections[1].title, "Representations and Warranties");
    }

    #[test]
    fn test_article_header_detection() {
        let detector = SectionDetector::new();
        let text = r#"
ARTICLE I - DEFINITIONS

"Administrative Agent" means the party serving as administrative agent.

ARTICLE II - THE CREDIT FACILITY

The Lenders agree to make available to the Borrower...
"#;

        let sections = detector.detect_sections(text, DocumentType::CreditAgreement);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "DEFINITIONS");
        assert!(sections[0].number.is_some());
    }

    #[test]
    fn test_section_header_detection() {
        let detector = SectionDetector::new();
        let text = r#"
SECTION 1.01 - Definitions

Terms used herein shall have the meanings assigned.

SECTION 1.02 - Rules of Interpretation

References to sections shall include all subsections.
"#;

        let sections = detector.detect_sections(text, DocumentType::CreditAgreement);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].title, "Definitions");
    }

    #[test]
    fn test_all_caps_header_detection() {
        let detector = SectionDetector::new();
        let text = r#"
RECITALS

WHEREAS, the Borrower desires to obtain credit facilities...

DEFINITIONS

The following terms shall have the following meanings...
"#;

        let sections = detector.detect_sections(text, DocumentType::CreditAgreement);
        assert!(sections.len() >= 2);
        assert!(sections.iter().any(|s| s.title.contains("RECITAL")));
        assert!(sections.iter().any(|s| s.title.contains("DEFINITION")));
    }

    #[test]
    fn test_assignment_section_detection() {
        let detector = SectionDetector::new();
        let text = r#"
RECITALS

This Assignment is made pursuant to the Credit Agreement.

ASSIGNMENT OF INTERESTS

Assignor hereby assigns to Assignee all rights and obligations.

REPRESENTATIONS AND WARRANTIES

Each party represents that it has the authority to enter into this Agreement.
"#;

        let sections = detector.detect_sections(text, DocumentType::Assignment);
        assert!(sections.len() >= 3);
        assert!(sections.iter().any(|s| s.title.contains("RECITAL")));
        assert!(sections.iter().any(|s| s.title.contains("ASSIGNMENT")));
        assert!(sections.iter().any(|s| s.title.contains("REPRESENTATION")));
    }

    #[test]
    fn test_content_extraction() {
        let detector = SectionDetector::new();
        let text = r#"
1. Definitions

This section contains important definitions.
Multiple lines of content here.

2. Representations and Warranties

More content in the representations section.
"#;

        let sections = detector.detect_sections(text, DocumentType::CreditAgreement);
        assert_eq!(sections.len(), 2);
        assert!(sections[0].content.contains("important definitions"));
        assert!(sections[0].content.contains("Multiple lines"));
        assert!(sections[1].content.contains("representations section"));
    }

    #[test]
    fn test_filter_irrelevant_sections() {
        let detector = SectionDetector::new();
        let text = r#"
UNRELATED HEADER

Some content that doesn't match document type.

DEFINITIONS

Relevant definitions here.

ANOTHER UNRELATED SECTION

More unrelated content.

REPRESENTATIONS AND WARRANTIES

Important representations.
"#;

        let sections = detector.detect_sections(text, DocumentType::CreditAgreement);
        // Should filter out unrelated sections
        assert!(sections.iter().all(|s| {
            let title = s.title.to_lowercase();
            title.contains("definition") || title.contains("representation")
        }));
    }
}
