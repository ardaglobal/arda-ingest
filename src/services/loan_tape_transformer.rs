use crate::{
    error::AppError,
    models::loan_tape::CreateLoanTapeRequest,
    services::deal_tape_parser::ParsedDealTape,
};
use chrono::{DateTime, NaiveDate, Utc};
use std::collections::HashMap;
use tracing::{debug, warn};
use uuid::Uuid;

/// Transformer for converting parsed deal tape data to loan tape API requests
pub struct LoanTapeTransformer;

impl LoanTapeTransformer {
    /// Transform a parsed deal tape into a vector of loan tape requests
    ///
    /// # Arguments
    /// * `parsed` - The parsed deal tape data
    /// * `originator_id` - The UUID of the originating company (must be provided)
    ///
    /// # Returns
    /// A vector of `CreateLoanTapeRequest` objects, one per valid row
    pub fn transform(
        parsed: &ParsedDealTape,
        originator_id: Uuid,
    ) -> Result<Vec<CreateLoanTapeRequest>, AppError> {
        let mut requests = Vec::new();

        for sheet in &parsed.sheets {
            debug!("Transforming sheet: {}", sheet.name);

            for (row_idx, row) in sheet.rows.iter().enumerate() {
                match Self::transform_row(row, originator_id, &sheet.name, row_idx) {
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
        originator_id: Uuid,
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
                        if !trimmed.is_empty() && trimmed != "NULL" && trimmed != "N/A" && trimmed != "-" {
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
            if let Ok(naive_datetime) = chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S") {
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
        .unwrap_or_else(|| chrono::Utc::now()); // Default to now if not provided

        // Extract optional fields (including company names for ARDA format)
        let _originator_name = get_value(&[
            "originator_name",
            "Originator Name",
            "Originator",
            "OriginatorName",
            "Lender",
            "Lender Name",
        ]);
        
        let _investor_name = get_value(&[
            "investor_name",
            "Investor Name",
            "Investor",
            "InvestorName",
            "Buyer",
        ]);
        
        let _borrower_name = get_value(&[
            "borrower_name",
            "Borrower Name",
            "Borrower",
            "BorrowerName",
            "Client",
        ]);

        let custom_deal_id = get_value(&["Loan ID", "Deal ID", "custom_deal_id", "loan_id"]);
        let title = get_value(&["Title", "Deal Title", "title", "DealTitle"]);
        let description = get_value(&["Description", "Notes", "description", "Desc"]);

        let investor_id = get_value(&["Investor ID", "investor_id", "InvestorID"]).and_then(|v| {
            Uuid::parse_str(&v)
                .ok()
                .or_else(|| {
                    warn!("Invalid investor_id UUID: {}", v);
                    None
                })
        });
        
        // NOTE: Company names (originator_name, investor_name, borrower_name) are stored
        // but not used here. They will be passed to the ARDA bulk upload API which will
        // resolve company names to UUIDs, creating companies if they don't exist.

        let asset_class = get_value(&["Asset Class", "asset_class", "AssetClass", "Asset"]);
        let industry = get_value(&["Industry", "Sector", "industry", "Ind", "Business"]);
        let region = get_value(&["Region", "Geography", "region", "Location", "Area"]);
        let risk_level = get_value(&["Risk Level", "Risk Grade", "risk_level", "Risk", "RiskLevel"]);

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
        .and_then(|v| {
            match v.to_lowercase().as_str() {
                "true" | "yes" | "1" => Some(true),
                "false" | "no" | "0" | "" => Some(false),
                _ => None,
            }
        });

        let state_transition_hash = get_value(&[
            "State Transition Hash",
            "Transaction Hash",
            "state_transition_hash",
            "StateTransitionHash",
            "TX Hash",
        ]);

        Ok(CreateLoanTapeRequest {
            originator_id,
            principal_amount,
            outstanding_balance,
            interest_rate_bps,
            deal_status,
            originated_at,
            custom_deal_id,
            title,
            description,
            investor_id,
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transform_row() {
        let mut row = HashMap::new();
        row.insert("Loan ID".to_string(), "LOAN-001".to_string());
        row.insert("Loan Amount".to_string(), "100000.00".to_string());
        row.insert("Outstanding Balance".to_string(), "95000.00".to_string());
        row.insert("Interest Rate".to_string(), "8.75".to_string());
        row.insert("Status".to_string(), "active".to_string());
        row.insert("Origination Date".to_string(), "1/15/2024".to_string());

        let originator_id = Uuid::new_v4();
        let result = LoanTapeTransformer::transform_row(&row, originator_id, "Sheet1", 0);

        assert!(result.is_ok());
        let request = result.unwrap();
        assert_eq!(request.principal_amount, "100000.00");
        assert_eq!(request.outstanding_balance, "95000.00");
        assert_eq!(request.interest_rate_bps, 875); // 8.75% = 875 bps
        assert_eq!(request.deal_status, "active");
    }
}
