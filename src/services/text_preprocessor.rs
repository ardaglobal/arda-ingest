use regex::Regex;
use tracing::debug;

use crate::models::document_types::DocumentType;
use crate::services::section_detector::{DetectedSection, SectionDetector};

/// Text preprocessor for cleaning OCR output before NuExtract
///
/// Removes bounding box coordinates, handles page breaks, and
/// structures text for optimal extraction results.
#[derive(Clone)]
pub struct TextPreprocessor {
    #[allow(dead_code)]
    bbox_pattern: Regex,
    #[allow(dead_code)]
    page_break_pattern: Regex,
    #[allow(dead_code)]
    excessive_whitespace: Regex,
    #[allow(dead_code)]
    section_detector: SectionDetector,
}

impl TextPreprocessor {
    /// Create a new text preprocessor
    pub fn new() -> Self {
        Self {
            // Matches patterns like: text[[115, 166, 860, 209]]
            bbox_pattern: Regex::new(r"(?m)^(text|sub_title|title)\[\[[\d,\s]+\]\]\s*\n?").unwrap(),
            // Matches page break markers
            page_break_pattern: Regex::new(r"---PAGE BREAK---").unwrap(),
            // Matches excessive whitespace (more than 2 newlines)
            excessive_whitespace: Regex::new(r"\n{3,}").unwrap(),
            section_detector: SectionDetector::new(),
        }
    }

    /// Clean OCR text for NuExtract processing
    ///
    /// Performs the following transformations:
    /// - Removes bounding box coordinates (e.g., `text[[x, y, w, h]]`)
    /// - Converts page breaks to clean section markers
    /// - Normalizes whitespace
    /// - Preserves document structure and formatting
    ///
    /// # Arguments
    /// * `ocr_text` - Raw OCR text with bounding boxes and markers
    ///
    /// # Returns
    /// Cleaned text ready for NuExtract processing
    pub fn preprocess(&self, ocr_text: &str) -> String {
        debug!("Preprocessing OCR text: {} characters", ocr_text.len());

        // Step 1: Remove bounding box coordinates
        let mut cleaned = self.bbox_pattern.replace_all(ocr_text, "").to_string();
        debug!("After bbox removal: {} characters", cleaned.len());

        // Step 2: Replace page break markers with clean separators
        cleaned = self.page_break_pattern
            .replace_all(&cleaned, "\n\n[PAGE BREAK]\n\n")
            .to_string();

        // Step 3: Normalize excessive whitespace
        cleaned = self.excessive_whitespace
            .replace_all(&cleaned, "\n\n")
            .to_string();

        // Step 4: Trim leading/trailing whitespace
        cleaned = cleaned.trim().to_string();

        debug!("Preprocessing complete: {} characters", cleaned.len());
        cleaned
    }

    /// Split text into logical sections for batch extraction
    ///
    /// NuExtract works best with focused text chunks (typically <200 words).
    /// This method splits text by page breaks and logical sections.
    ///
    /// # Arguments
    /// * `text` - Preprocessed text
    ///
    /// # Returns
    /// Vector of text sections
    #[allow(dead_code)]
    pub fn split_into_sections(&self, text: &str) -> Vec<String> {
        // Split by page breaks first
        let pages: Vec<&str> = text.split("[PAGE BREAK]").collect();

        let mut sections = Vec::new();

        for page in pages {
            let page = page.trim();
            if page.is_empty() {
                continue;
            }

            // If page is reasonably sized, keep it as one section
            let word_count = page.split_whitespace().count();
            if word_count <= 200 {
                sections.push(page.to_string());
                continue;
            }

            // For large pages, split by double newlines (paragraph breaks)
            let paragraphs: Vec<&str> = page.split("\n\n").collect();
            let mut current_section = String::new();
            let mut current_word_count = 0;

            for paragraph in paragraphs {
                let paragraph = paragraph.trim();
                if paragraph.is_empty() {
                    continue;
                }

                let para_word_count = paragraph.split_whitespace().count();

                // If adding this paragraph would exceed limit, save current section
                if current_word_count + para_word_count > 200 && !current_section.is_empty() {
                    sections.push(current_section.clone());
                    current_section.clear();
                    current_word_count = 0;
                }

                // Add paragraph to current section
                if !current_section.is_empty() {
                    current_section.push_str("\n\n");
                }
                current_section.push_str(paragraph);
                current_word_count += para_word_count;
            }

            // Don't forget the last section
            if !current_section.is_empty() {
                sections.push(current_section);
            }
        }

        debug!("Split text into {} sections", sections.len());
        sections
    }

    /// Split text into sections based on document structure detection
    ///
    /// Uses regex patterns to identify section headers specific to each document type
    /// (e.g., "Definitions", "Representations and Warranties", etc.) and splits
    /// the text accordingly. This provides more intelligent sectioning than simple
    /// page breaks or paragraph splitting.
    ///
    /// # Arguments
    /// * `text` - Preprocessed text
    /// * `doc_type` - Document type for section detection
    ///
    /// # Returns
    /// Vector of text sections based on detected document structure
    #[allow(dead_code)]
    pub fn split_by_detected_sections(
        &self,
        text: &str,
        doc_type: DocumentType,
    ) -> Vec<String> {
        let detected = self.section_detector.detect_sections(text, doc_type);

        if detected.is_empty() {
            debug!("No sections detected, falling back to basic splitting");
            return self.split_into_sections(text);
        }

        debug!(
            "Detected {} document sections:\n{}",
            detected.len(),
            SectionDetector::summarize_sections(&detected)
        );

        // Convert detected sections to text chunks
        detected
            .into_iter()
            .map(|section| {
                // Include section title in content for context
                if let Some(number) = section.number {
                    format!("{} - {}\n\n{}", number, section.title, section.content)
                } else {
                    format!("{}\n\n{}", section.title, section.content)
                }
            })
            .filter(|text| !text.trim().is_empty())
            .collect()
    }

    /// Get detected sections with metadata
    ///
    /// This method returns the full `DetectedSection` objects with metadata
    /// like line numbers, section numbers, etc. Useful for debugging or
    /// advanced processing workflows.
    #[allow(dead_code)]
    pub fn detect_sections_with_metadata(
        &self,
        text: &str,
        doc_type: DocumentType,
    ) -> Vec<DetectedSection> {
        self.section_detector.detect_sections(text, doc_type)
    }
}

impl Default for TextPreprocessor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bbox_removal() {
        let preprocessor = TextPreprocessor::new();

        let input = r#"sub_title[[116, 95, 273, 133]]
## Actors

text[[115, 166, 860, 209]]
The purpose of this page is to provide an overview."#;

        let expected = r#"## Actors

The purpose of this page is to provide an overview."#;

        let result = preprocessor.preprocess(input);
        assert_eq!(result, expected);
    }

    #[test]
    fn test_page_break_handling() {
        let preprocessor = TextPreprocessor::new();

        let input = r#"First page content
---PAGE BREAK---
Second page content"#;

        let result = preprocessor.preprocess(input);
        assert!(result.contains("[PAGE BREAK]"));
        assert!(!result.contains("---PAGE BREAK---"));
    }

    #[test]
    fn test_full_preprocessing() {
        let preprocessor = TextPreprocessor::new();

        let input = r#"sub_title[[116, 95, 273, 133]]
## Actors

text[[115, 166, 860, 209]]
The purpose of this page is to provide an overview of the key actors.



text[[115, 280, 791, 324]]
Plain English: The company that takes the loan.

---PAGE BREAK---

text[[125, 91, 704, 134]]
Coordinate legal drafting of the Credit Agreement."#;

        let result = preprocessor.preprocess(input);

        // Should not contain bounding boxes
        assert!(!result.contains("[["));
        assert!(!result.contains("]]"));

        // Should not contain text/sub_title markers
        assert!(!result.contains("text[["));
        assert!(!result.contains("sub_title[["));

        // Should have clean page break
        assert!(result.contains("[PAGE BREAK]"));

        // Should preserve content
        assert!(result.contains("## Actors"));
        assert!(result.contains("Plain English"));
        assert!(result.contains("Credit Agreement"));
    }

    #[test]
    fn test_split_into_sections() {
        let preprocessor = TextPreprocessor::new();

        let text = r#"First section content here.

Second section content here.

[PAGE BREAK]

Third section on new page."#;

        let sections = preprocessor.split_into_sections(text);

        // Should split by page breaks
        assert!(sections.len() >= 2);

        // Content should be preserved
        let all_content = sections.join(" ");
        assert!(all_content.contains("First section"));
        assert!(all_content.contains("Third section"));
    }

    #[test]
    fn test_split_large_section() {
        let preprocessor = TextPreprocessor::new();

        // Create a text with > 200 words
        let mut large_text = String::new();
        for i in 0..50 {
            large_text.push_str(&format!("This is paragraph {}. It contains some content about actors and responsibilities. More text here to make it longer.\n\n", i));
        }

        let sections = preprocessor.split_into_sections(&large_text);

        // Should be split into multiple sections
        assert!(sections.len() > 1);

        // Each section should be reasonable size
        for section in &sections {
            let word_count = section.split_whitespace().count();
            assert!(word_count <= 220, "Section has {} words", word_count);
        }
    }
}
