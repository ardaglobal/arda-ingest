use crate::error::AppError;
use calamine::{open_workbook_from_rs, Reader, Xlsx};
use csv::ReaderBuilder;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Cursor;
use tracing::{debug, error, info};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csv_parsing() {
        let csv_data = b"Loan ID,Interest Rate,State\n123,12.5,CA\n456,10.2,NY";
        let result = DealTapeParser::parse_csv(csv_data, "test.csv");

        assert!(result.is_ok());
        let parsed = result.unwrap();
        assert_eq!(parsed.sheets.len(), 1);
        assert_eq!(parsed.total_rows, 2);
        assert_eq!(
            parsed.sheets[0].headers,
            vec!["Loan ID", "Interest Rate", "State"]
        );
    }
}
