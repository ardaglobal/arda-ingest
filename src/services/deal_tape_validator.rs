use crate::error::AppError;
use crate::services::deal_tape_parser::ParsedDealTape;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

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
    /// Required columns that must be present
    /// Only Loan ID is truly required - other columns are validated if present but not required
    const REQUIRED_COLUMNS: &'static [&'static str] = &["Loan ID"];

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
                let mut row_has_error = false;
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

                // Check for required Loan ID (flexible matching)
                if let Some(loan_id) = find_column("Loan ID") {
                    if loan_id.is_empty() {
                        all_errors.push(format!(
                            "Sheet '{}', Row {}: Missing required 'Loan ID'",
                            sheet.name, row_num
                        ));
                        row_has_error = true;
                    }
                } else {
                    all_errors.push(format!(
                        "Sheet '{}', Row {}: Missing required 'Loan ID'",
                        sheet.name, row_num
                    ));
                    row_has_error = true;
                }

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
        use chrono::DateTime;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_numeric() {
        assert!(DealTapeValidator::validate_numeric("12.5").is_ok());
        assert!(DealTapeValidator::validate_numeric("0").is_ok());
        assert!(DealTapeValidator::validate_numeric("-10.5").is_ok());
        assert!(DealTapeValidator::validate_numeric("abc").is_err());
        assert!(DealTapeValidator::validate_numeric("").is_err());
    }

    #[test]
    fn test_validate_date() {
        assert!(DealTapeValidator::validate_date("6/13/2022").is_ok());
        assert!(DealTapeValidator::validate_date("1/1/2016").is_ok());
        assert!(DealTapeValidator::validate_date("2022-06-13").is_ok());
        assert!(DealTapeValidator::validate_date("invalid").is_err());
    }

    #[test]
    fn test_check_required_columns() {
        // Test with all required columns present
        let headers_complete = vec![
            "Loan ID".to_string(),
            "Asofdate".to_string(),
            "Interest Rate".to_string(),
        ];
        let missing_complete = DealTapeValidator::check_required_columns(&headers_complete);
        assert!(missing_complete.is_empty()); // Should have no missing required columns

        // Test with missing required columns
        let headers_incomplete = vec!["Asofdate".to_string(), "Interest Rate".to_string()];
        let missing_incomplete = DealTapeValidator::check_required_columns(&headers_incomplete);
        assert!(!missing_incomplete.is_empty()); // Should be missing "Loan ID"
        assert!(missing_incomplete.contains(&"Loan ID".to_string()));
    }
}
