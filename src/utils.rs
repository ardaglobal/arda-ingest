//! String utility functions for safe Unicode handling
//!
//! This module provides safe alternatives to direct string slicing operations
//! that can panic when dealing with multi-byte UTF-8 characters (CJK, emoji, etc.).

/// Safely truncate a string at a character boundary
///
/// Returns a string slice truncated to at most `max_bytes` bytes,
/// guaranteed to end on a UTF-8 character boundary. If the slice would
/// split a multi-byte character, truncates to the previous boundary.
///
/// # Arguments
///
/// * `s` - The string to truncate
/// * `max_bytes` - Maximum number of bytes (not characters) to include
///
/// # Returns
///
/// A string slice that is at most `max_bytes` long, guaranteed to be
/// valid UTF-8 and end on a character boundary.
///
/// # Examples
///
/// ```
/// use arda_ingest::utils::truncate_safe;
///
/// // ASCII text
/// assert_eq!(truncate_safe("Hello", 3), "Hel");
/// assert_eq!(truncate_safe("Hello", 10), "Hello");
///
/// // Multi-byte characters (Chinese - 3 bytes each)
/// assert_eq!(truncate_safe("你好", 3), "你");
/// assert_eq!(truncate_safe("你好", 2), "");
///
/// // Emoji (4 bytes)
/// assert_eq!(truncate_safe("🦀Rust", 4), "🦀");
/// assert_eq!(truncate_safe("🦀Rust", 5), "🦀R");
/// ```
pub fn truncate_safe(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }

    // Try to slice at max_bytes
    match s.get(..max_bytes) {
        Some(slice) => slice,
        None => {
            // Not on character boundary, find the previous boundary
            let mut end = max_bytes;
            while end > 0 && !s.is_char_boundary(end) {
                end -= 1;
            }
            &s[..end]
        }
    }
}

/// Format a string for logging with truncation and ellipsis
///
/// Returns a string suitable for logging, truncated at character boundaries
/// with "..." appended if truncated. This is a convenience wrapper around
/// `truncate_safe` for common logging use cases.
///
/// # Arguments
///
/// * `s` - The string to format
/// * `max_bytes` - Maximum number of bytes before adding ellipsis
///
/// # Returns
///
/// A String that is either the full input (if <= max_bytes) or a
/// truncated version with "..." appended.
///
/// # Examples
///
/// ```
/// use arda_ingest::utils::format_for_log;
///
/// assert_eq!(format_for_log("Hello World", 20), "Hello World");
/// assert_eq!(format_for_log("Hello World", 8), "Hello Wo...");
/// assert_eq!(format_for_log("你好世界", 6), "你好...");
/// ```
pub fn format_for_log(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        s.to_string()
    } else {
        let truncated = truncate_safe(s, max_bytes);
        format!("{}...", truncated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate_safe_ascii() {
        assert_eq!(truncate_safe("Hello", 3), "Hel");
        assert_eq!(truncate_safe("Hello", 5), "Hello");
        assert_eq!(truncate_safe("Hello", 10), "Hello");
        assert_eq!(truncate_safe("", 5), "");
        assert_eq!(truncate_safe("a", 0), "");
    }

    #[test]
    fn test_truncate_safe_multibyte() {
        // Chinese characters (3 bytes each)
        assert_eq!(truncate_safe("你好", 3), "你");
        assert_eq!(truncate_safe("你好", 2), "");
        assert_eq!(truncate_safe("你好", 6), "你好");
        assert_eq!(truncate_safe("你好", 7), "你好");

        // Japanese text (mix of character sizes)
        assert_eq!(truncate_safe("こんにちは", 6), "こん"); // Each hiragana is 3 bytes

        // Korean (3 bytes each)
        assert_eq!(truncate_safe("안녕하세요", 6), "안녕");
    }

    #[test]
    fn test_truncate_safe_emoji() {
        // Single emoji (4 bytes)
        assert_eq!(truncate_safe("🦀", 2), "");
        assert_eq!(truncate_safe("🦀", 3), "");
        assert_eq!(truncate_safe("🦀", 4), "🦀");
        assert_eq!(truncate_safe("🦀", 10), "🦀");

        // Emoji with text
        assert_eq!(truncate_safe("🦀Rust", 4), "🦀");
        assert_eq!(truncate_safe("🦀Rust", 5), "🦀R");
        assert_eq!(truncate_safe("Hello🦀", 5), "Hello");
        assert_eq!(truncate_safe("Hello🦀", 9), "Hello🦀");
    }

    #[test]
    fn test_truncate_safe_mixed_content() {
        // English with Chinese
        assert_eq!(truncate_safe("Hello你好", 8), "Hello你");
        assert_eq!(truncate_safe("Hello你好", 11), "Hello你好");

        // Complex mix
        let mixed = "Borrower: 某某公司 (ABC Company)";
        let truncated = truncate_safe(mixed, 20);
        assert!(truncated.len() <= 20);
        assert!(truncated.is_char_boundary(truncated.len()));
    }

    #[test]
    fn test_truncate_safe_special_chars() {
        // Currency symbols
        assert_eq!(truncate_safe("¥1,000", 2), "¥"); // ¥ is 2 bytes
        assert_eq!(truncate_safe("€100", 3), "€"); // € is 3 bytes

        // Mathematical symbols
        assert_eq!(truncate_safe("π≈3.14", 2), "π"); // π is 2 bytes
    }

    #[test]
    fn test_truncate_safe_boundary_cases() {
        // Test exactly at character boundaries
        let chinese = "你好世界"; // 4 chars × 3 bytes = 12 bytes
        assert_eq!(truncate_safe(chinese, 3), "你"); // Exactly one char
        assert_eq!(truncate_safe(chinese, 6), "你好"); // Exactly two chars
        assert_eq!(truncate_safe(chinese, 9), "你好世"); // Exactly three chars
        assert_eq!(truncate_safe(chinese, 12), "你好世界"); // All chars

        // Test one byte before boundary
        assert_eq!(truncate_safe(chinese, 2), ""); // Can't fit any 3-byte char
        assert_eq!(truncate_safe(chinese, 5), "你"); // Can only fit one char
        assert_eq!(truncate_safe(chinese, 8), "你好"); // Can only fit two chars
    }

    #[test]
    fn test_format_for_log_ascii() {
        assert_eq!(format_for_log("Hello World", 20), "Hello World");
        assert_eq!(format_for_log("Hello World", 11), "Hello World");
        assert_eq!(format_for_log("Hello World", 10), "Hello Worl...");
        assert_eq!(format_for_log("Hello World", 8), "Hello Wo...");
        assert_eq!(format_for_log("Hello World", 5), "Hello...");
    }

    #[test]
    fn test_format_for_log_multibyte() {
        assert_eq!(format_for_log("你好世界", 12), "你好世界");
        assert_eq!(format_for_log("你好世界", 9), "你好世...");
        assert_eq!(format_for_log("你好世界", 6), "你好...");
        assert_eq!(format_for_log("你好世界", 3), "你...");

        // Mixed content
        assert_eq!(format_for_log("Hello你好", 8), "Hello你...");
        assert_eq!(format_for_log("Hello你好", 5), "Hello...");
    }

    #[test]
    fn test_format_for_log_emoji() {
        assert_eq!(format_for_log("🦀", 10), "🦀");
        assert_eq!(format_for_log("🦀Rust", 4), "🦀...");
        assert_eq!(format_for_log("🦀Rust", 5), "🦀R...");
    }

    #[test]
    fn test_format_for_log_empty() {
        assert_eq!(format_for_log("", 10), "");
        assert_eq!(format_for_log("", 0), "");
    }

    #[test]
    fn test_real_world_scenario() {
        // Simulate the exact scenario from extract.rs:151
        let text_with_chinese = "--- Page 1 ---\n12/8/25 , 3:57 PM\nEX-10.1 1 pdex_ex10z1.htm CREDIT AGREEMENT\nCREDIT AGREEMENT\nthe года ( hač各项款τές Europa в\nC\n阐释咒(\nfor和网络敏\n simulated Wrapper Part 1\nC\n象征法\nütisch eng Michael Proton\nC\n进门方面的描述";

        // This should not panic (the original &text[..200] would panic)
        let preview = format_for_log(text_with_chinese, 200);
        assert!(!preview.is_empty());

        // Verify it's valid UTF-8
        assert!(preview.chars().count() > 0);
    }

    #[test]
    fn test_all_multibyte_sizes() {
        // 1-byte UTF-8 (ASCII)
        assert_eq!(truncate_safe("A", 1), "A");

        // 2-byte UTF-8
        assert_eq!(truncate_safe("Ñ", 2), "Ñ");
        assert_eq!(truncate_safe("Ñ", 1), "");

        // 3-byte UTF-8
        assert_eq!(truncate_safe("你", 3), "你");
        assert_eq!(truncate_safe("你", 2), "");

        // 4-byte UTF-8
        assert_eq!(truncate_safe("🦀", 4), "🦀");
        assert_eq!(truncate_safe("🦀", 3), "");
    }
}
