//! Tests for matching and normalization services
//!
//! This module contains tests for:
//! - Covenant subtype matching (fuzzy matching with Jaro-Winkler)
//! - Entity name normalization (removing titles and roles)
//! - Document type classification

use arda_ingest::models::document::DocumentType;
use arda_ingest::services::{
    collateral_entity_matcher::CollateralEntityMatcher,
    covenant_matcher::{CovenantMatcher, HIGH_CONFIDENCE_THRESHOLD, MEDIUM_CONFIDENCE_THRESHOLD},
    document_classifier::{ClassificationConfidence, DocumentClassifier},
};

// ============================================================================
// COVENANT MATCHER TESTS
// ============================================================================

#[test]
fn test_exact_match() {
    let result = CovenantMatcher::match_subtype("Leverage Ratio", "Financial");
    assert_eq!(result.confidence_score, 1.0);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
    assert_eq!(result.match_method, "exact");
    assert!(!result.requires_review);
}

#[test]
fn test_case_insensitive() {
    let result = CovenantMatcher::match_subtype("leverage ratio", "Financial");
    assert_eq!(result.confidence_score, 1.0);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
    assert_eq!(result.match_method, "exact");
}

#[test]
fn test_case_uppercase() {
    let result = CovenantMatcher::match_subtype("LEVERAGE RATIO", "Financial");
    assert_eq!(result.confidence_score, 1.0);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
}

#[test]
fn test_extra_whitespace() {
    let result = CovenantMatcher::match_subtype("  Leverage   Ratio  ", "Financial");
    assert_eq!(result.confidence_score, 1.0);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
}

#[test]
fn test_fuzzy_match_high_confidence() {
    // "Leverage Ratios" (plural) should match "Leverage Ratio"
    let result = CovenantMatcher::match_subtype("Leverage Ratios", "Financial");
    assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
    assert!(!result.requires_review);
}

#[test]
fn test_fuzzy_match_medium_confidence() {
    // "Lverage Ratio" (typo) should match with medium-high confidence
    let result = CovenantMatcher::match_subtype("Lverage Ratio", "Financial");
    assert!(result.confidence_score >= MEDIUM_CONFIDENCE_THRESHOLD);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
}

#[test]
fn test_category_boost() {
    // "Maintain Insurance Coverage" should match "Maintain Insurance" (Affirmative)
    // Category boost should help match within the correct category
    let result = CovenantMatcher::match_subtype("Maintain Insurance Coverage", "Affirmative");
    assert_eq!(result.matched_subtype, "Maintain Insurance");
    assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
}

#[test]
fn test_fuzzy_match_typo() {
    // "Leverge Ratio" (typo) should still match
    let result = CovenantMatcher::match_subtype("Leverge Ratio", "Financial");
    assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
    assert_eq!(result.matched_subtype, "Leverage Ratio");
}

#[test]
fn test_abbreviation_fccr() {
    // "FCCR" should match "Fixed Charge Coverage Ratio"
    let result = CovenantMatcher::match_subtype("FCCR", "Financial");
    // This might not be high confidence due to very different lengths
    assert_eq!(result.matched_subtype, "Fixed Charge Coverage Ratio");
}

#[test]
fn test_partial_match() {
    // "Pay Tax" should match "Pay Taxes" (close match with plural)
    let result = CovenantMatcher::match_subtype("Pay Tax", "Affirmative");
    assert_eq!(result.matched_subtype, "Pay Taxes");
    assert!(result.confidence_score >= HIGH_CONFIDENCE_THRESHOLD);
}

#[test]
fn test_no_match_unknown_covenant() {
    let result = CovenantMatcher::match_subtype("CompletelyUnknownCovenant", "Financial");
    assert!(result.confidence_score < MEDIUM_CONFIDENCE_THRESHOLD);
    assert!(result.requires_review);
    assert_eq!(result.match_method, "fuzzy_low");
}

#[test]
fn test_reporting_covenant() {
    let result = CovenantMatcher::match_subtype("Compliance Certificate", "Reporting");
    assert_eq!(result.confidence_score, 1.0);
    assert_eq!(result.matched_subtype, "Compliance Certificate");
}

#[test]
fn test_negative_covenant() {
    let result = CovenantMatcher::match_subtype("Restricted Payments", "Negative");
    assert_eq!(result.confidence_score, 1.0);
    assert_eq!(result.matched_subtype, "Restricted Payments");
}

// Note: get_subtypes_for_type and normalize_text are private implementation details
// These tests were removed as they test internal methods not part of the public API

// ============================================================================
// ENTITY MATCHER TESTS
// ============================================================================

#[test]
fn test_administrative_agent_removal() {
    let result = CollateralEntityMatcher::match_entity(
        "JPMorgan Chase Bank, N.A., as Administrative Agent",
        "secured_party",
    );
    assert_eq!(result.normalized_name, "jpmorgan chase bank, n.a.");
    assert_eq!(result.confidence, 0.95);
    assert_eq!(result.match_method, "title_extraction");
}

#[test]
fn test_borrower_designation_removal() {
    let result = CollateralEntityMatcher::match_entity("XPEL, Inc. (the \"Borrower\")", "grantor");
    assert_eq!(result.normalized_name, "xpel, inc.");
    assert_eq!(result.confidence, 0.95);
    assert_eq!(result.match_method, "title_extraction");
}

#[test]
fn test_collateral_agent_removal() {
    let result = CollateralEntityMatcher::match_entity(
        "Bank of America, N.A., as Collateral Agent",
        "secured_party",
    );
    assert_eq!(result.normalized_name, "bank of america, n.a.");
    assert_eq!(result.confidence, 0.95);
}

#[test]
fn test_no_title_direct_name() {
    let result = CollateralEntityMatcher::match_entity("Wells Fargo Bank", "secured_party");
    assert_eq!(result.normalized_name, "wells fargo bank");
    assert_eq!(result.confidence, 0.75);
    assert_eq!(result.match_method, "direct");
}

#[test]
fn test_grantor_designation() {
    let result =
        CollateralEntityMatcher::match_entity("Dunkin' Donuts, Inc., a Borrower", "grantor");
    assert_eq!(result.normalized_name, "dunkin' donuts, inc.");
    assert_eq!(result.confidence, 0.95);
}

#[test]
fn test_multiple_whitespace_normalization() {
    let result = CollateralEntityMatcher::match_entity("  Bank  of  America  ", "secured_party");
    assert_eq!(result.normalized_name, "bank of america");
}

// Note: normalize_text is a private implementation detail
// This test was removed as it tests an internal method not part of the public API

// ============================================================================
// DOCUMENT CLASSIFIER TESTS
// ============================================================================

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
