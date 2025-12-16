//! Loan tape CSV processing pipeline
//!
//! This module handles the complete lifecycle of loan tape CSV processing

use crate::error::AppError;
use crate::models::loan_tape::CreateLoanTapeRequest;
use calamine::{open_workbook_from_rs, Reader, Xlsx};
use chrono::{DateTime, NaiveDate, Utc};
use csv::ReaderBuilder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;
use tracing::{debug, error, info, warn};

// ============================================================================
// FORMAT DETECTION
// ============================================================================

/// Detected loan tape format type
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoanTapeFormat {
    /// Traditional loan tape format with fields like "Loan ID", "Loan Amount", "Interest Rate"
    Traditional,
    /// ARDA database schema format with fields like "originator_name", "principal_amount", "interest_rate_bps"
    Arda,
    /// Mixed format containing fields from both traditional and ARDA formats
    Mixed,
    /// Unknown or custom format that doesn't match known patterns
    Unknown,
}

impl LoanTapeFormat {
    /// Get a human-readable description of the format
    pub fn description(&self) -> &str {
        match self {
            Self::Traditional => "Traditional loan tape format (Loan ID, Loan Amount, etc.)",
            Self::Arda => "ARDA database format (originator_name, principal_amount, etc.)",
            Self::Mixed => "Mixed format (combination of traditional and ARDA fields)",
            Self::Unknown => "Unknown or custom format",
        }
    }
}

/// Service for detecting loan tape CSV format
pub struct FormatDetector;

impl FormatDetector {
    /// Normalize a field name for comparison (lowercase, no spaces/underscores/dashes)
    fn normalize(s: &str) -> String {
        s.to_lowercase()
            .replace(" ", "")
            .replace("_", "")
            .replace("-", "")
    }

    /// Detect the format of a loan tape based on CSV headers
    ///
    /// # Arguments
    /// * `headers` - The CSV column headers
    ///
    /// # Returns
    /// The detected format type
    pub fn detect_format(headers: &[String]) -> LoanTapeFormat {
        info!("Detecting loan tape format from {} headers", headers.len());
        debug!("Headers: {:?}", headers);

        // Normalize all headers for comparison
        let normalized_headers: Vec<String> = headers.iter().map(|h| Self::normalize(h)).collect();

        // Check for ARDA format indicators (database schema field names)
        let arda_indicators = [
            "originatorname",
            "investorname",
            "borrowername",
            "interestratebps",
            "principalamount",
            "outstandingbalance",
            "dealstatus",
            "originatedat",
        ];

        let arda_matches = normalized_headers
            .iter()
            .filter(|h| arda_indicators.contains(&h.as_str()))
            .count();

        // Check for traditional loan tape indicators
        let traditional_indicators = [
            "loanid",
            "loanamount",
            "interestrate",
            "apr",
            "originationdate",
            "asofdate",
            "loanagejmob",
            "beginningbalance",
            "endingbalance",
        ];

        let traditional_matches = normalized_headers
            .iter()
            .filter(|h| traditional_indicators.contains(&h.as_str()))
            .count();

        // Determine format based on indicator matches
        let format = match (arda_matches, traditional_matches) {
            // Strong ARDA indicators (3+ matches), few or no traditional indicators
            (arda, trad) if arda >= 3 && trad <= 1 => LoanTapeFormat::Arda,

            // Strong traditional indicators (3+ matches), few or no ARDA indicators
            (arda, trad) if trad >= 3 && arda <= 1 => LoanTapeFormat::Traditional,

            // Both have significant matches - mixed format
            (arda, trad) if arda >= 2 && trad >= 2 => LoanTapeFormat::Mixed,

            // Some ARDA indicators present
            (arda, _) if arda >= 2 => LoanTapeFormat::Arda,

            // Some traditional indicators present
            (_, trad) if trad >= 2 => LoanTapeFormat::Traditional,

            // Not enough matches to determine format
            _ => LoanTapeFormat::Unknown,
        };

        info!(
            "Detected format: {:?} (ARDA indicators: {}, Traditional indicators: {})",
            format, arda_matches, traditional_matches
        );
        debug!("Format description: {}", format.description());

        format
    }
}

// ============================================================================
// PARSING
// ============================================================================

/// Represents a parsed deal tape sheet/file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DealTapeSheet {
    /// Sheet name (for Excel) or file name (for CSV)
    pub name: String,
    /// Column headers
    pub headers: Vec<String>,
    /// Rows of data (each row is a map of column_name -> value)
    pub rows: Vec<HashMap<String, String>>,
}

/// Represents a fully parsed deal tape with all sheets
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedDealTape {
    /// All sheets/tables in the deal tape
    pub sheets: Vec<DealTapeSheet>,
    /// Total number of rows across all sheets
    pub total_rows: usize,
    /// File format (xlsx or csv)
    pub format: String,
}

/// Deal tape parser service
pub struct DealTapeParser;

impl DealTapeParser {
    /// Parse an Excel (.xlsx) file
    ///
    /// Processes all sheets in the workbook and returns structured data
    pub fn parse_excel(file_bytes: &[u8], filename: &str) -> Result<ParsedDealTape, AppError> {
        info!(
            "Parsing Excel file: {} ({} bytes)",
            filename,
            file_bytes.len()
        );

        // Create cursor from bytes
        let cursor = Cursor::new(file_bytes);

        // Open workbook
        let mut workbook: Xlsx<_> = open_workbook_from_rs(cursor).map_err(|e| {
            error!("Failed to open Excel workbook: {}", e);
            AppError::ValidationError(format!("Invalid Excel file: {}", e))
        })?;

        let sheet_names = workbook.sheet_names().to_vec();
        info!("Found {} sheets: {:?}", sheet_names.len(), sheet_names);

        let mut sheets = Vec::new();
        let mut total_rows = 0;

        // Process each sheet
        for sheet_name in sheet_names {
            debug!("Processing sheet: {}", sheet_name);

            let range = match workbook.worksheet_range(&sheet_name) {
                Ok(range) => range,
                Err(e) => {
                    error!("Failed to read sheet {}: {}", sheet_name, e);
                    return Err(AppError::ValidationError(format!(
                        "Failed to read sheet: {}",
                        e
                    )));
                }
            };

            // Get dimensions
            let (row_count, col_count) = range.get_size();
            debug!("Sheet dimensions: {} rows x {} cols", row_count, col_count);

            if row_count == 0 {
                info!("Skipping empty sheet: {}", sheet_name);
                continue;
            }

            // Extract headers from first row
            let mut headers = Vec::new();
            for col in 0..col_count {
                let cell = range.get_value((0_u32, col as u32));
                let header = cell
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| format!("Column_{}", col + 1));
                headers.push(header);
            }

            debug!("Headers: {:?}", headers);

            // Extract data rows (skip header row)
            let mut rows = Vec::new();
            for row in 1..row_count {
                let mut row_data = HashMap::new();

                for (col, header) in headers.iter().enumerate() {
                    let cell = range.get_value((row as u32, col as u32));
                    let value = cell.map(|v| v.to_string()).unwrap_or_default();

                    row_data.insert(header.clone(), value);
                }

                rows.push(row_data);
            }

            let data_row_count = rows.len();
            total_rows += data_row_count;

            info!(
                "Parsed sheet '{}': {} data rows",
                sheet_name, data_row_count
            );

            sheets.push(DealTapeSheet {
                name: sheet_name,
                headers,
                rows,
            });
        }

        info!(
            "Excel parsing complete: {} sheets, {} total rows",
            sheets.len(),
            total_rows
        );

        Ok(ParsedDealTape {
            sheets,
            total_rows,
            format: "xlsx".to_string(),
        })
    }

    /// Parse a CSV file
    ///
    /// Returns a single sheet containing the CSV data
    pub fn parse_csv(file_bytes: &[u8], filename: &str) -> Result<ParsedDealTape, AppError> {
        info!(
            "Parsing CSV file: {} ({} bytes)",
            filename,
            file_bytes.len()
        );

        let mut reader = ReaderBuilder::new()
            .has_headers(true)
            .from_reader(file_bytes);

        // Extract headers
        let headers: Vec<String> = reader
            .headers()
            .map_err(|e| {
                error!("Failed to read CSV headers: {}", e);
                AppError::ValidationError(format!("Invalid CSV format: {}", e))
            })?
            .iter()
            .map(|h| h.to_string())
            .collect();

        debug!("CSV headers: {:?}", headers);

        // Extract data rows
        let mut rows = Vec::new();
        for (idx, result) in reader.records().enumerate() {
            let record = result.map_err(|e| {
                error!("Failed to read CSV row {}: {}", idx + 1, e);
                AppError::ValidationError(format!("Invalid CSV row {}: {}", idx + 1, e))
            })?;

            let mut row_data = HashMap::new();
            for (col_idx, header) in headers.iter().enumerate() {
                let value = record.get(col_idx).unwrap_or_default().to_string();

                row_data.insert(header.clone(), value);
            }

            rows.push(row_data);
        }

        let total_rows = rows.len();
        info!("CSV parsing complete: {} rows", total_rows);

        Ok(ParsedDealTape {
            sheets: vec![DealTapeSheet {
                name: filename.to_string(),
                headers,
                rows,
            }],
            total_rows,
            format: "csv".to_string(),
        })
    }

    /// Auto-detect format and parse deal tape
    ///
    /// Detects whether the file is Excel or CSV based on filename extension
    pub fn parse(file_bytes: &[u8], filename: &str) -> Result<ParsedDealTape, AppError> {
        let extension = filename.rsplit('.').next().unwrap_or("").to_lowercase();

        match extension.as_str() {
            "xlsx" | "xls" => Self::parse_excel(file_bytes, filename),
            "csv" => Self::parse_csv(file_bytes, filename),
            _ => {
                error!("Unsupported file format: {}", extension);
                Err(AppError::ValidationError(format!(
                    "Unsupported file format: {}. Only .xlsx, .xls, and .csv are supported.",
                    extension
                )))
            }
        }
    }
}

// ============================================================================
// VALIDATION
// ============================================================================

/// Validation result for a deal tape
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    /// Whether validation passed
    pub valid: bool,
    /// List of validation errors
    pub errors: Vec<String>,
    /// List of validation warnings (non-critical issues)
    pub warnings: Vec<String>,
    /// Statistics about the validation
    pub stats: ValidationStats,
}

/// Statistics from validation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationStats {
    /// Total number of rows validated
    pub total_rows: usize,
    /// Number of rows with errors
    pub rows_with_errors: usize,
    /// Number of rows with warnings
    pub rows_with_warnings: usize,
    /// Number of valid rows
    pub valid_rows: usize,
}

/// Deal tape validator service
pub struct DealTapeValidator;

impl DealTapeValidator {
    /// No columns are strictly required - validation focuses on data type correctness
    /// This allows for flexible CSV formats (traditional loan tape, ARDA format, custom formats)
    const REQUIRED_COLUMNS: &'static [&'static str] = &[];

    /// Numeric columns
    const NUMERIC_COLUMNS: &'static [&'static str] = &[
        "Interest Rate",
        "APR",
        "Loan Age/MOB",
        "Term (in months)",
        "Annual Income",
        "Loan Amount",
        "Beginning Balance",
        "Ending Balance",
        "Scheduled Principal Payment",
        "Scheduled Interest Payment",
        "Principal Payment made",
        "Interest Payment",
        "Monthly Payment Amount",
        "Prepayment Amount",
        "Charge-Off Principal Amount",
        "Charge-Off Interest Amount",
        "Days Past Due",
        "FICO – FICO of borrower at origination",
        "DTI – Debt to Income Ratio",
        "DEBTUTILIZATION – Debt Utilization ratio",
        "Principal Payment Recoveries",
        "Interest Payment Recoveries",
        "CreditInqInlast12Month",
        "AccountOpenedInLast24Months",
        "OpenCreditLine",
        "DQPast24Months",
    ];

    /// Date columns
    const DATE_COLUMNS: &'static [&'static str] = &[
        "Asofdate",
        "Origination Date",
        "Maturity Date",
        "Charge-Off Date",
        "last_payment_date",
    ];

    /// Validate a parsed deal tape
    ///
    /// Checks for required columns, validates data types, and returns detailed results
    pub fn validate(parsed: &ParsedDealTape) -> Result<ValidationResult, AppError> {
        info!("Validating deal tape with {} sheets", parsed.sheets.len());

        let mut all_errors = Vec::new();
        let mut all_warnings = Vec::new();
        let mut total_rows = 0;
        let mut rows_with_errors = 0;
        let mut rows_with_warnings = 0;

        for sheet in &parsed.sheets {
            debug!("Validating sheet: {}", sheet.name);

            // Check for required columns
            let missing_columns = Self::check_required_columns(&sheet.headers);
            if !missing_columns.is_empty() {
                all_errors.push(format!(
                    "Sheet '{}': Missing required columns: {}",
                    sheet.name,
                    missing_columns.join(", ")
                ));
            }

            // Validate each row
            for (row_idx, row) in sheet.rows.iter().enumerate() {
                let row_num = row_idx + 2; // +2 because: 1 for header, 1 for 1-indexing
                let row_has_error = false;
                let mut row_has_warning = false;

                // Helper to find column value with flexible matching
                let find_column = |column_name: &str| -> Option<String> {
                    let normalized_target =
                        column_name.to_lowercase().replace(" ", "").replace("_", "");
                    for (key, value) in row.iter() {
                        let normalized_key = key.to_lowercase().replace(" ", "").replace("_", "");
                        if normalized_key == normalized_target {
                            return Some(value.clone());
                        }
                    }
                    None
                };

                // Validate numeric columns
                for col in Self::NUMERIC_COLUMNS {
                    if let Some(value) = find_column(col) {
                        if !value.is_empty() && value != "NULL" && value != "N/A" && value != "-" {
                            if let Err(e) = Self::validate_numeric(&value) {
                                all_warnings.push(format!(
                                    "Sheet '{}', Row {}, Column '{}': {}",
                                    sheet.name, row_num, col, e
                                ));
                                row_has_warning = true;
                            }
                        }
                    }
                }

                // Validate date columns
                for col in Self::DATE_COLUMNS {
                    if let Some(value) = find_column(col) {
                        if !value.is_empty() && value != "NULL" && value != "N/A" && value != "-" {
                            if let Err(e) = Self::validate_date(&value) {
                                all_warnings.push(format!(
                                    "Sheet '{}', Row {}, Column '{}': {}",
                                    sheet.name, row_num, col, e
                                ));
                                row_has_warning = true;
                            }
                        }
                    }
                }

                // No longer require Loan ID - all fields are optional
                // Rows are validated based on data type correctness, not field presence

                if row_has_error {
                    rows_with_errors += 1;
                } else if row_has_warning {
                    rows_with_warnings += 1;
                }

                total_rows += 1;
            }
        }

        let valid_rows = total_rows - rows_with_errors;
        let valid = all_errors.is_empty();

        if !valid {
            warn!("Validation failed with {} errors", all_errors.len());
        } else if !all_warnings.is_empty() {
            info!("Validation passed with {} warnings", all_warnings.len());
        } else {
            info!("Validation passed with no issues");
        }

        Ok(ValidationResult {
            valid,
            errors: all_errors,
            warnings: all_warnings,
            stats: ValidationStats {
                total_rows,
                rows_with_errors,
                rows_with_warnings,
                valid_rows,
            },
        })
    }

    /// Check for missing required columns
    ///
    /// Handles flexible column naming: case-insensitive, underscores vs spaces
    fn check_required_columns(headers: &[String]) -> Vec<String> {
        let mut missing = Vec::new();

        // Normalize a column name for comparison (lowercase, no spaces/underscores)
        fn normalize(s: &str) -> String {
            s.to_lowercase().replace(" ", "").replace("_", "")
        }

        for required in Self::REQUIRED_COLUMNS {
            let normalized_required = normalize(required);
            let found = headers.iter().any(|h| normalize(h) == normalized_required);

            if !found {
                missing.push(required.to_string());
            }
        }

        missing
    }

    /// Validate a numeric value
    fn validate_numeric(value: &str) -> Result<f64, String> {
        value
            .parse::<f64>()
            .map_err(|_| format!("Invalid numeric value: '{}'", value))
    }

    /// Validate a date value
    ///
    /// Supports common date formats: MM/DD/YYYY, YYYY-MM-DD, ISO 8601 (with or without timezone)
    fn validate_date(value: &str) -> Result<NaiveDate, String> {
        // Try MM/DD/YYYY format
        if let Ok(date) = NaiveDate::parse_from_str(value, "%m/%d/%Y") {
            return Ok(date);
        }

        // Try YYYY-MM-DD format
        if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
            return Ok(date);
        }

        // Try M/D/YYYY format (single digit month/day)
        if let Ok(date) = NaiveDate::parse_from_str(value, "%-m/%-d/%Y") {
            return Ok(date);
        }

        // Try ISO 8601 datetime with timezone (e.g., 2024-01-15T09:30:00Z)
        if let Ok(datetime) = DateTime::parse_from_rfc3339(value) {
            return Ok(datetime.date_naive());
        }

        // Try ISO 8601 datetime without timezone (e.g., 2024-01-15T09:30:00)
        if let Ok(datetime) = chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S") {
            return Ok(datetime.date());
        }

        Err(format!(
            "Invalid date format: '{}' (expected MM/DD/YYYY, YYYY-MM-DD, or ISO 8601)",
            value
        ))
    }
}

// ============================================================================
// TRANSFORMATION
// ============================================================================

/// Transformer for converting parsed deal tape data to loan tape API requests
pub struct LoanTapeTransformer;

impl LoanTapeTransformer {
    /// Transform a parsed deal tape into a vector of loan tape requests
    ///
    /// # Arguments
    /// * `parsed` - The parsed deal tape data
    ///
    /// # Returns
    /// A vector of `CreateLoanTapeRequest` objects, one per valid row
    ///
    /// # Note
    /// Company names are extracted from CSV and sent to server for resolution.
    /// The server will resolve names to UUIDs and create companies if needed.
    pub fn transform(parsed: &ParsedDealTape) -> Result<Vec<CreateLoanTapeRequest>, AppError> {
        let mut requests = Vec::new();

        for sheet in &parsed.sheets {
            debug!("Transforming sheet: {}", sheet.name);

            for (row_idx, row) in sheet.rows.iter().enumerate() {
                match Self::transform_row(row, &sheet.name, row_idx) {
                    Ok(request) => requests.push(request),
                    Err(e) => {
                        warn!(
                            "Failed to transform row {} in sheet {}: {}",
                            row_idx + 1,
                            sheet.name,
                            e
                        );
                    }
                }
            }
        }

        if requests.is_empty() {
            return Err(AppError::ValidationError(
                "No valid loan tape records found in the parsed data".to_string(),
            ));
        }

        debug!("Transformed {} loan tape records", requests.len());
        Ok(requests)
    }

    /// Transform a single row into a loan tape request
    fn transform_row(
        row: &HashMap<String, String>,
        _sheet_name: &str,
        _row_idx: usize,
    ) -> Result<CreateLoanTapeRequest, AppError> {
        // Helper to get a value with flexible column name matching
        let get_value = |column_names: &[&str]| -> Option<String> {
            for name in column_names {
                let normalized_target = name.to_lowercase().replace(" ", "").replace("_", "");
                for (key, value) in row.iter() {
                    let normalized_key = key.to_lowercase().replace(" ", "").replace("_", "");
                    if normalized_key == normalized_target {
                        let trimmed = value.trim();
                        if !trimmed.is_empty()
                            && trimmed != "NULL"
                            && trimmed != "N/A"
                            && trimmed != "-"
                        {
                            return Some(trimmed.to_string());
                        }
                    }
                }
            }
            None
        };

        // Helper to parse decimal string
        let parse_decimal = |value: &str| -> Result<String, String> {
            value
                .parse::<f64>()
                .map(|v| format!("{:.2}", v))
                .map_err(|_| format!("Invalid decimal: {}", value))
        };

        // Helper to parse integer
        let parse_int = |value: &str| -> Result<i32, String> {
            value
                .parse::<i32>()
                .map_err(|_| format!("Invalid integer: {}", value))
        };

        // Helper to parse date
        let parse_date = |value: &str| -> Result<DateTime<Utc>, String> {
            // Try MM/DD/YYYY format
            if let Ok(date) = NaiveDate::parse_from_str(value, "%m/%d/%Y") {
                return Ok(date.and_hms_opt(0, 0, 0).unwrap().and_utc());
            }

            // Try YYYY-MM-DD format
            if let Ok(date) = NaiveDate::parse_from_str(value, "%Y-%m-%d") {
                return Ok(date.and_hms_opt(0, 0, 0).unwrap().and_utc());
            }

            // Try M/D/YYYY format (single digit month/day)
            if let Ok(date) = NaiveDate::parse_from_str(value, "%-m/%-d/%Y") {
                return Ok(date.and_hms_opt(0, 0, 0).unwrap().and_utc());
            }

            // Try ISO 8601 datetime with timezone (e.g., 2024-01-15T09:30:00Z)
            if let Ok(datetime) = DateTime::parse_from_rfc3339(value) {
                return Ok(datetime.with_timezone(&Utc));
            }

            // Try ISO 8601 datetime without timezone (e.g., 2024-01-15T09:30:00)
            if let Ok(naive_datetime) =
                chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S")
            {
                return Ok(naive_datetime.and_utc());
            }

            Err(format!("Invalid date format: {}", value))
        };

        // Extract fields (all are now optional for flexibility)
        // Support multiple field name variations (traditional + ARDA format)
        let principal_amount = get_value(&[
            "Loan Amount",
            "Principal Amount",
            "principal_amount",
            "Principal",
            "Loan Amt",
        ])
        .and_then(|v| parse_decimal(&v).ok())
        .unwrap_or_else(|| "0.00".to_string()); // Default to 0 if not provided

        let outstanding_balance = get_value(&[
            "Outstanding Balance",
            "Ending Balance",
            "Current Balance",
            "outstanding_balance",
            "Balance",
            "Current Bal",
        ])
        .and_then(|v| parse_decimal(&v).ok())
        .unwrap_or_else(|| principal_amount.clone()); // Default to principal amount if not provided

        let interest_rate_bps = get_value(&[
            "Interest Rate",
            "APR",
            "interest_rate",
            "interest_rate_bps",
            "interest_rate_apr",
            "Rate",
            "InterestRate",
        ])
        .and_then(|v| {
            // Parse as percentage and convert to basis points
            let rate = v.parse::<f64>().ok()?;

            // If rate is > 1, assume it's already in percentage (e.g., 8.75) or BPS (e.g., 875)
            // If rate is <= 1, assume it's in decimal (e.g., 0.0875)
            let bps = if rate > 100.0 {
                // Likely already in BPS
                rate.round() as i32
            } else if rate > 1.0 {
                // Percentage
                (rate * 100.0).round() as i32
            } else {
                // Decimal
                (rate * 10000.0).round() as i32
            };

            Some(bps)
        })
        .unwrap_or(0); // Default to 0 if not provided

        let deal_status = get_value(&[
            "Status",
            "Deal Status",
            "Loan Status",
            "deal_status",
            "status",
            "DealStatus",
        ])
        .unwrap_or_else(|| "active".to_string())
        .to_lowercase();

        let originated_at = get_value(&[
            "Origination Date",
            "originated_at",
            "Orig Date",
            "OriginationDate",
            "Originated At",
        ])
        .and_then(|v| parse_date(&v).ok())
        .unwrap_or_else(chrono::Utc::now); // Default to now if not provided

        // Extract company names (required for new API format)
        // The server will resolve these names to UUIDs and create companies if needed
        let originator_name = get_value(&[
            "originator_name",
            "Originator Name",
            "Originator",
            "OriginatorName",
            "Lender",
            "Lender Name",
        ])
        .unwrap_or_else(|| "Unknown Originator".to_string());

        let investor_name = get_value(&[
            "investor_name",
            "Investor Name",
            "Investor",
            "InvestorName",
            "Buyer",
        ])
        .unwrap_or_else(|| "Unknown Investor".to_string());

        let borrower_name = get_value(&[
            "borrower_name",
            "Borrower Name",
            "Borrower",
            "BorrowerName",
            "Client",
        ]);

        let custom_deal_id = get_value(&["Loan ID", "Deal ID", "custom_deal_id", "loan_id"]);
        let title = get_value(&["Title", "Deal Title", "title", "DealTitle"]);
        let description = get_value(&["Description", "Notes", "description", "Desc"]);

        let asset_class = get_value(&["Asset Class", "asset_class", "AssetClass", "Asset"]);
        let industry = get_value(&["Industry", "Sector", "industry", "Ind", "Business"]);
        let region = get_value(&["Region", "Geography", "region", "Location", "Area"]);
        let risk_level = get_value(&[
            "Risk Level",
            "Risk Grade",
            "risk_level",
            "Risk",
            "RiskLevel",
        ]);

        let maturity_date = get_value(&[
            "Maturity Date",
            "maturity_date",
            "MaturityDate",
            "Maturity",
            "End Date",
        ])
        .and_then(|v| parse_date(&v).ok());

        let payment_frequency = get_value(&[
            "Payment Frequency",
            "payment_frequency",
            "PaymentFrequency",
            "Frequency",
            "Payment Freq",
        ]);

        let collateral_type = get_value(&[
            "Collateral Type",
            "collateral_type",
            "CollateralType",
            "Collateral",
        ]);
        let collateral_value = get_value(&[
            "Collateral Value",
            "collateral_value",
            "CollateralValue",
            "Collateral Val",
        ])
        .and_then(|v| parse_decimal(&v).ok());

        let ltv_ratio = get_value(&[
            "LTV",
            "LTV Ratio",
            "Loan to Value",
            "ltv_ratio",
            "LTVRatio",
            "Loan-to-Value",
        ])
        .and_then(|v| {
            // Parse as decimal (e.g., 0.7143 or 71.43)
            v.parse::<f64>().ok().map(|val| {
                // If value is > 1, assume it's a percentage (e.g., 71.43%)
                let ratio = if val > 1.0 { val / 100.0 } else { val };
                format!("{:.4}", ratio)
            })
        });

        let dscr = get_value(&[
            "DSCR",
            "Debt Service Coverage Ratio",
            "dscr",
            "DSCRatio",
            "Debt Service Ratio",
        ])
        .and_then(|v| parse_decimal(&v).ok());

        let credit_score = get_value(&[
            "FICO",
            "Credit Score",
            "FICO Score",
            "credit_score",
            "CreditScore",
            "FICO – FICO of borrower at origination",
        ])
        .and_then(|v| parse_int(&v).ok());

        let proof_included = get_value(&[
            "Proof Included",
            "proof_included",
            "ProofIncluded",
            "ZK Proof",
        ])
        .and_then(|v| match v.to_lowercase().as_str() {
            "true" | "yes" | "1" => Some(true),
            "false" | "no" | "0" | "" => Some(false),
            _ => None,
        });

        let state_transition_hash = get_value(&[
            "State Transition Hash",
            "Transaction Hash",
            "state_transition_hash",
            "StateTransitionHash",
            "TX Hash",
        ]);

        Ok(CreateLoanTapeRequest {
            originator_name,
            investor_name,
            borrower_name,
            principal_amount,
            outstanding_balance,
            interest_rate_bps,
            deal_status,
            originated_at,
            custom_deal_id,
            title,
            description,
            asset_class,
            industry,
            region,
            risk_level,
            maturity_date,
            payment_frequency,
            collateral_type,
            collateral_value,
            ltv_ratio,
            dscr,
            credit_score,
            proof_included,
            state_transition_hash,
            document_id: None, // Set at bulk request level for CSV uploads
        })
    }
}
