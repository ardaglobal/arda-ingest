use regex::Regex;
use tracing::debug;

/// Text preprocessor for cleaning OCR output before NuExtract
///
/// Removes bounding box coordinates, handles page breaks, and
/// structures text for optimal extraction results.
#[derive(Clone)]
pub struct TextPreprocessor {
    bbox_pattern: Regex,
    page_break_pattern: Regex,
    excessive_whitespace: Regex,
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
        cleaned = self
            .page_break_pattern
            .replace_all(&cleaned, "\n\n[PAGE BREAK]\n\n")
            .to_string();

        // Step 3: Normalize excessive whitespace
        cleaned = self
            .excessive_whitespace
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
}

impl Default for TextPreprocessor {
    fn default() -> Self {
        Self::new()
    }
}

