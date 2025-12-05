use arda_ingest::services::{
    deal_tape_parser::DealTapeParser, deal_tape_validator::DealTapeValidator,
    format_detector::FormatDetector, loan_tape_transformer::LoanTapeTransformer,
};
use std::fs;

#[test]
fn test_arda_format_csv_ingestion() {
    // Read the test CSV file (skip test if file doesn't exist)
    let csv_path = "/Users/sevey/Desktop/Arda Docs/loan_tape_2025-11-25_131636.csv";
    let csv_bytes = match fs::read(csv_path) {
        Ok(bytes) => bytes,
        Err(_) => {
            println!("⚠️  Test CSV file not found at: {}", csv_path);
            println!("   Skipping test (file is environment-specific)");
            return;
        }
    };

    // Step 1: Parse the CSV
    let parsed = DealTapeParser::parse_csv(&csv_bytes, "loan_tape_2025-11-25_131636.csv")
        .expect("Failed to parse CSV");

    println!(
        "✓ Parsed CSV: {} sheets, {} total rows",
        parsed.sheets.len(),
        parsed.total_rows
    );
    assert_eq!(parsed.sheets.len(), 1, "CSV should have 1 sheet");
    assert!(parsed.total_rows > 0, "CSV should have rows");

    let first_sheet = &parsed.sheets[0];
    println!("  Headers: {:?}", first_sheet.headers);

    // Step 2: Detect format
    let format = FormatDetector::detect_format(&first_sheet.headers);
    println!("✓ Detected format: {:?} - {}", format, format.description());

    // Should detect as ARDA format based on field names
    assert!(
        matches!(
            format,
            arda_ingest::services::format_detector::LoanTapeFormat::Arda
        ),
        "Should detect ARDA format"
    );

    // Step 3: Validate (should pass with all optional fields)
    let validation = DealTapeValidator::validate(&parsed).expect("Validation should not error");

    println!("✓ Validation result:");
    println!("  Valid: {}", validation.valid);
    println!("  Errors: {}", validation.errors.len());
    println!("  Warnings: {}", validation.warnings.len());
    println!("  Stats: {:?}", validation.stats);

    if !validation.errors.is_empty() {
        println!("  Error details: {:?}", validation.errors);
    }
    if !validation.warnings.is_empty() {
        println!(
            "  Warning details (first 5): {:?}",
            &validation.warnings[..5.min(validation.warnings.len())]
        );
    }

    // With relaxed validation, this should pass
    assert!(
        validation.valid,
        "Validation should pass with relaxed rules"
    );

    // Step 4: Transform to loan tape requests (no originator_id needed - extracted from CSV)
    let requests =
        LoanTapeTransformer::transform(&parsed).expect("Failed to transform to loan tape requests");

    println!("✓ Transformed {} loan tape records", requests.len());

    // Should have transformed all non-empty rows (26 rows in CSV, minus 1 header, minus 1 empty = 24)
    assert!(
        requests.len() >= 20,
        "Should have at least 20 transformed records"
    );

    // Verify first record has expected fields (including company names)
    let first_record = &requests[0];
    println!("\n✓ First record sample:");
    println!("  Originator Name: {}", first_record.originator_name);
    println!("  Investor Name: {}", first_record.investor_name);
    println!("  Borrower Name: {:?}", first_record.borrower_name);
    println!("  Principal: {}", first_record.principal_amount);
    println!(
        "  Outstanding Balance: {}",
        first_record.outstanding_balance
    );
    println!("  Interest Rate (BPS): {}", first_record.interest_rate_bps);
    println!("  Deal Status: {}", first_record.deal_status);
    println!("  Title: {:?}", first_record.title);
    println!("  Industry: {:?}", first_record.industry);
    println!("  Asset Class: {:?}", first_record.asset_class);

    // Check that data was parsed correctly
    assert!(
        !first_record.originator_name.is_empty(),
        "Originator name should not be empty"
    );
    assert!(
        !first_record.investor_name.is_empty(),
        "Investor name should not be empty"
    );
    assert!(
        first_record.interest_rate_bps > 0,
        "Interest rate should be positive"
    );
    assert!(
        !first_record.principal_amount.is_empty(),
        "Principal amount should not be empty"
    );
    assert!(
        !first_record.outstanding_balance.is_empty(),
        "Outstanding balance should not be empty"
    );

    // Verify company names were extracted from CSV
    assert_eq!(
        first_record.originator_name, "Global Healthcare Inc #1",
        "Originator name should match CSV"
    );
    assert_eq!(
        first_record.investor_name, "Matt Investor Corp",
        "Investor name should match CSV"
    );

    println!("\n✅ All tests passed! CSV ingestion with company names is working correctly.");
}

#[test]
fn test_field_name_variations() {
    // Test that various field name formats are recognized
    let test_variations = vec![
        ("originator_name", true),
        ("Originator Name", true),
        ("OriginatorName", true),
        ("principal_amount", true),
        ("Principal Amount", true),
        ("PrincipalAmount", true),
        ("interest_rate_bps", true),
        ("InterestRateBps", true),
    ];

    for (field, should_match) in test_variations {
        let headers = vec![field.to_string()];
        let has_field = FormatDetector::has_field(
            &headers,
            &["originator_name", "principal_amount", "interest_rate_bps"],
        );

        if should_match {
            assert!(has_field, "Should recognize field: {}", field);
        }
    }

    println!("✅ Field name variation tests passed!");
}
