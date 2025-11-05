//! Test Modal OCR client with detailed logging
//!
//! Run with: cargo run --example test_modal_ocr
//!
//! This example tests the Modal OCR client with full debug logging
//! to diagnose connection and processing issues.

use arda_ingest::{
    config::ModalConfig,
    services::modal_ocr::ModalOcrClient,
};
use std::path::PathBuf;
use tracing::{error, info, Level};
use tracing_subscriber::FmtSubscriber;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing with DEBUG level for detailed logs
    let subscriber = FmtSubscriber::builder()
        .with_max_level(Level::DEBUG)
        .with_line_number(true)
        .with_file(true)
        .with_target(true)
        .pretty()
        .finish();

    tracing::subscriber::set_global_default(subscriber)
        .expect("Failed to set tracing subscriber");

    info!("=== Modal OCR Test Utility ===");
    info!("");

    // Load environment variables from .env file
    dotenv::dotenv().ok();

    // Get Modal OCR endpoint from environment
    let ocr_endpoint = std::env::var("MODAL_OCR_ENDPOINT")
        .expect("MODAL_OCR_ENDPOINT must be set in .env");

    info!("Modal OCR Endpoint: {}", ocr_endpoint);
    info!("");

    // Create Modal config
    let config = ModalConfig {
        ocr_endpoint: ocr_endpoint.clone(),
        extract_endpoint: "".to_string(), // Not needed for this test
        embedding_endpoint: "".to_string(), // Not needed for this test
    };

    // Create OCR client
    let client = ModalOcrClient::new(config);
    info!("Modal OCR client initialized");
    info!("");

    // Perform health check
    info!("Performing health check...");
    match client.health_check().await {
        Ok(_) => info!("✓ Health check passed"),
        Err(e) => error!("✗ Health check failed: {}", e),
    }
    info!("");

    // Get PDF file path from command line or use default
    let pdf_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "credit_agreement.pdf".to_string());

    let pdf_path = PathBuf::from(&pdf_path);

    if !pdf_path.exists() {
        error!("PDF file not found: {}", pdf_path.display());
        error!("");
        error!("Usage: cargo run --example test_modal_ocr [path/to/file.pdf]");
        error!("Default: cargo run --example test_modal_ocr  (uses credit_agreement.pdf)");
        std::process::exit(1);
    }

    info!("Loading PDF file: {}", pdf_path.display());

    // Read PDF file
    let pdf_bytes = std::fs::read(&pdf_path)
        .expect("Failed to read PDF file");

    info!("PDF file loaded: {} bytes", pdf_bytes.len());
    info!("");

    // Process document
    info!("Starting OCR processing...");
    info!("This may take a few minutes for large documents");
    info!("");

    let start_time = std::time::Instant::now();

    match client.process_document(pdf_bytes, pdf_path.file_name().unwrap().to_str().unwrap()).await {
        Ok(result) => {
            let duration = start_time.elapsed();

            info!("✓ OCR processing completed in {:.2}s", duration.as_secs_f64());
            info!("");
            info!("=== OCR Results ===");
            info!("Text length: {} characters", result.text.len());
            info!("Page count: {:?}", result.metadata.page_count);
            info!("Language: {:?}", result.metadata.language);
            info!("Confidence: {:?}", result.metadata.confidence);
            info!("Processing time: {:?}ms", result.metadata.processing_time_ms);
            info!("Model version: {:?}", result.metadata.model_version);

            if !result.metadata.warnings.is_empty() {
                info!("Warnings:");
                for warning in &result.metadata.warnings {
                    info!("  - {}", warning);
                }
            }

            info!("");
            info!("=== Text Preview (first 500 chars) ===");
            let preview = if result.text.len() > 500 {
                format!("{}...", &result.text[..500])
            } else {
                result.text.clone()
            };
            info!("{}", preview);
            info!("");

            info!("✓ Test completed successfully");
        }
        Err(e) => {
            let duration = start_time.elapsed();
            error!("✗ OCR processing failed after {:.2}s", duration.as_secs_f64());
            error!("");
            error!("Error: {}", e);
            error!("");
            error!("=== Troubleshooting ===");
            error!("1. Check that the Modal OCR endpoint is deployed and running");
            error!("2. Verify MODAL_OCR_ENDPOINT in .env is correct");
            error!("3. Check Modal application logs for detailed error information");
            error!("4. Run the diagnostic script: ./debug-modal-ocr.sh");
            error!("5. Ensure the PDF file is valid and not corrupted");
            std::process::exit(1);
        }
    }

    Ok(())
}
