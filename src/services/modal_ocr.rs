use crate::{
    config::ModalConfig,
    error::AppError,
    models::pipeline::{OcrMetadata, OcrResult},
};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info, warn};

/// Modal OCR client for DeepSeek multimodal OCR model
///
/// Streams PDF bytes to Modal-hosted DeepSeek OCR endpoint
/// and returns extracted text with metadata.
///
/// Uses a global semaphore to limit total concurrent requests across
/// all documents, preventing Modal service overload during batch processing.
#[derive(Clone)]
pub struct ModalOcrClient {
    client: Client,
    ocr_endpoint: String,
    /// Global semaphore limiting total concurrent OCR API requests
    /// across all documents and all client instances
    global_request_limiter: Arc<Semaphore>,
}

/// Request payload for OCR endpoint
#[derive(Debug, Serialize)]
struct OcrRequest {
    /// Base64-encoded PDF document
    #[serde(skip_serializing_if = "Option::is_none")]
    pdf_base64: Option<String>,

    /// Image base64 (if processing image instead of PDF)
    #[serde(skip_serializing_if = "Option::is_none")]
    image_base64: Option<String>,

    /// PDF URL (if providing URL instead of base64)
    #[serde(skip_serializing_if = "Option::is_none")]
    pdf_url: Option<String>,

    /// Image URL (if providing URL instead of base64)
    #[serde(skip_serializing_if = "Option::is_none")]
    image_url: Option<String>,
}

/// Response from OCR endpoint
#[derive(Debug, Deserialize)]
struct OcrResponse {
    /// Extracted text
    text: String,

    /// Number of pages
    #[serde(default)]
    page_count: Option<usize>,

    /// Detected language
    #[serde(default)]
    language: Option<String>,

    /// Confidence score
    #[serde(default)]
    confidence: Option<f64>,

    /// Processing time in milliseconds
    #[serde(default)]
    processing_time_ms: Option<f64>,

    /// Model version
    #[serde(default)]
    model_version: Option<String>,

    /// Warnings
    #[serde(default)]
    warnings: Vec<String>,
}

impl ModalOcrClient {
    /// Create a new Modal OCR client
    pub fn new(config: ModalConfig) -> Self {
        // Global limit for concurrent OCR requests across ALL documents
        let max_concurrent_requests = std::env::var("MAX_CONCURRENT_OCR_REQUESTS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3); // Default to 3 concurrent OCR requests (OCR is more resource-intensive)

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(600)) // 10 minutes (for cold starts and slow OCR processing)
            .build()
            .expect("Failed to build HTTP client");

        info!(
            "Initialized Modal OCR client: {} (max concurrent requests: {})",
            config.ocr_endpoint,
            max_concurrent_requests
        );

        Self {
            client,
            ocr_endpoint: config.ocr_endpoint,
            global_request_limiter: Arc::new(Semaphore::new(max_concurrent_requests)),
        }
    }

    /// Process a PDF document and extract text via OCR
    ///
    /// # Arguments
    /// * `pdf_bytes` - Raw PDF file bytes
    /// * `filename` - Original filename (for logging/debugging)
    ///
    /// # Returns
    /// OCR result with extracted text and metadata
    pub async fn process_document(
        &self,
        pdf_bytes: Vec<u8>,
        filename: &str,
    ) -> Result<OcrResult, AppError> {
        info!(
            "Processing document via Modal OCR: {} ({} bytes)",
            filename,
            pdf_bytes.len()
        );

        debug!(
            "Request details: endpoint={}, filename={}",
            self.ocr_endpoint,
            filename
        );

        // Base64 encode the PDF
        debug!("Encoding PDF to base64...");
        let pdf_base64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &pdf_bytes);

        debug!("Base64 encoded size: {} characters", pdf_base64.len());

        // Create JSON request payload
        let request_payload = OcrRequest {
            pdf_base64: Some(pdf_base64),
            image_base64: None,
            pdf_url: None,
            image_url: None,
        };

        debug!("Waiting for global OCR request permit...");

        // Acquire global semaphore permit to limit concurrent requests across all documents
        let _permit = self.global_request_limiter.acquire().await
            .map_err(|e| {
                error!("Failed to acquire global OCR request limiter: {}", e);
                AppError::InternalError(format!("Semaphore error: {}", e))
            })?;

        info!("Acquired global OCR request permit, sending POST request to Modal OCR endpoint");

        // Send request to Modal OCR endpoint
        let response = self
            .client
            .post(&self.ocr_endpoint)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .send()
            .await
            .map_err(|e| {
                error!("Failed to send OCR request to {}: {}", self.ocr_endpoint, e);
                AppError::ExternalApiError(format!("Modal OCR request failed: {}", e))
            })?;

        // Note: _permit is automatically dropped here, releasing the semaphore

        let status = response.status();
        debug!("Received response from Modal OCR: status={}", status);

        match status {
            StatusCode::OK => {
                debug!("OCR request successful");

                let ocr_response: OcrResponse = response
                    .json()
                    .await
                    .map_err(|e| {
                        error!("Failed to parse OCR response: {}", e);
                        AppError::ExternalApiError(format!(
                            "Failed to parse Modal OCR response: {}",
                            e
                        ))
                    })?;

                // Debug: Log OCR response metadata
                debug!("OCR response metadata: page_count={:?}, language={:?}, confidence={:?}, processing_time_ms={:?}",
                    ocr_response.page_count,
                    ocr_response.language,
                    ocr_response.confidence,
                    ocr_response.processing_time_ms
                );

                // Clean up the OCR text to remove special tokens
                let cleaned_text = Self::clean_ocr_text(&ocr_response.text);

                info!(
                    "OCR completed: {} pages, {} characters extracted (cleaned: {})",
                    ocr_response.page_count.unwrap_or(0),
                    ocr_response.text.len(),
                    cleaned_text.len()
                );

                // Warn if page_count is missing
                if ocr_response.page_count.is_none() {
                    warn!("⚠️  Modal OCR response did not include page_count - check Modal service configuration");
                }

                Ok(OcrResult {
                    text: cleaned_text,
                    metadata: OcrMetadata {
                        page_count: ocr_response.page_count,
                        language: ocr_response.language,
                        confidence: ocr_response.confidence,
                        processing_time_ms: ocr_response.processing_time_ms,
                        model_version: ocr_response.model_version,
                        warnings: ocr_response.warnings,
                    },
                })
            }
            StatusCode::BAD_REQUEST => {
                let headers = format!("{:?}", response.headers());
                let error_text = response.text().await.unwrap_or_default();
                error!("OCR bad request (400)");
                error!("Response headers: {}", headers);
                error!("Response body: {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid document for OCR: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                let headers = format!("{:?}", response.headers());
                let error_text = response.text().await.unwrap_or_default();
                error!("OCR unauthorized (401)");
                error!("Response headers: {}", headers);
                error!("Response body: {}", error_text);
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check Modal API key".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let headers = format!("{:?}", response.headers());
                let error_text = response.text().await.unwrap_or_default();
                error!("OCR server error (500)");
                error!("Response headers: {}", headers);
                error!("Response body: {}", error_text);
                error!("This error typically indicates an issue on the Modal OCR service side");
                Err(AppError::ExternalApiError(format!(
                    "Modal OCR server error (500): {}",
                    error_text
                )))
            }
            _ => {
                let headers = format!("{:?}", response.headers());
                let error_text = response.text().await.unwrap_or_default();
                error!("Unexpected OCR response status {}", status);
                error!("Response headers: {}", headers);
                error!("Response body: {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Health check for OCR endpoint
    #[allow(dead_code)]
    pub async fn health_check(&self) -> Result<(), AppError> {
        debug!("Performing health check on Modal OCR endpoint");

        // Try a simple GET request to check if endpoint is reachable
        let response = self
            .client
            .get(&self.ocr_endpoint)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| {
                error!("Health check failed: {}", e);
                AppError::ExternalApiError(format!("OCR endpoint unreachable: {}", e))
            })?;

        if response.status().is_success() || response.status() == StatusCode::METHOD_NOT_ALLOWED {
            info!("Modal OCR endpoint is healthy");
            Ok(())
        } else {
            error!("Health check failed with status: {}", response.status());
            Err(AppError::ExternalApiError(format!(
                "OCR endpoint unhealthy: {}",
                response.status()
            )))
        }
    }

    /// Clean OCR text by removing special tokens and artifacts from DeepSeek model
    ///
    /// Removes:
    /// - Special tokens like <|ref|>, <|box|>, <|...|>, etc.
    /// - Model control tokens
    /// - Excessive whitespace while preserving document structure
    fn clean_ocr_text(text: &str) -> String {
        use regex::Regex;

        // Remove special tokens commonly found in DeepSeek OCR output
        // Pattern matches: <|...anything...|>
        let special_token_pattern = Regex::new(r"<\|[^|]*\|>").unwrap();
        let mut cleaned = special_token_pattern.replace_all(text, "").to_string();

        // Remove standalone angle brackets with pipe symbols
        let angle_pipe_pattern = Regex::new(r"<\||\|>").unwrap();
        cleaned = angle_pipe_pattern.replace_all(&cleaned, "").to_string();

        // Clean up excessive newlines (more than 2 consecutive)
        let excessive_newlines = Regex::new(r"\n{3,}").unwrap();
        cleaned = excessive_newlines.replace_all(&cleaned, "\n\n").to_string();

        // Clean up spaces before punctuation
        let space_before_punct = Regex::new(r"\s+([.,;:!?)])").unwrap();
        cleaned = space_before_punct.replace_all(&cleaned, "$1").to_string();

        // Trim leading/trailing whitespace
        cleaned.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ocr_client_creation() {
        let config = ModalConfig {
            ocr_endpoint: "https://test.modal.run/ocr".to_string(),
            extract_endpoint: "https://test.modal.run/extract".to_string(),
            embedding_endpoint: "https://test.modal.run/embed".to_string(),
            ocr_health_endpoint: "https://test.modal.run/ocr-health".to_string(),
            extract_health_endpoint: "https://test.modal.run/extract-health".to_string(),
            embedding_health_endpoint: "https://test.modal.run/embed-health".to_string(),
        };

        let client = ModalOcrClient::new(config);
        assert_eq!(client.ocr_endpoint, "https://test.modal.run/ocr");
    }

    #[test]
    fn test_clean_ocr_text() {
        // Test removing special tokens (realistic DeepSeek tokens)
        let dirty_text = "<|ref|>This is some text<|box|> with special tokens<|end|>";
        let cleaned = ModalOcrClient::clean_ocr_text(dirty_text);
        assert_eq!(cleaned, "This is some text with special tokens");

        // Test removing ellipsis token
        let dirty_text2 = "<|...|>This is text with more content";
        let cleaned2 = ModalOcrClient::clean_ocr_text(dirty_text2);
        assert_eq!(cleaned2, "This is text with more content");

        // Test cleaning excessive newlines
        let dirty_text3 = "Line 1\n\n\n\n\nLine 2";
        let cleaned3 = ModalOcrClient::clean_ocr_text(dirty_text3);
        assert_eq!(cleaned3, "Line 1\n\nLine 2");

        // Test cleaning spaces before punctuation
        let dirty_text4 = "Hello , world !";
        let cleaned4 = ModalOcrClient::clean_ocr_text(dirty_text4);
        assert_eq!(cleaned4, "Hello, world!");

        // Test combination (realistic example from DeepSeek OCR)
        let dirty_text5 = "<|ref|>Hello , world !\n\n\n\nNext line<|end|>";
        let cleaned5 = ModalOcrClient::clean_ocr_text(dirty_text5);
        assert_eq!(cleaned5, "Hello, world!\n\nNext line");

        // Test with incomplete tokens (edge case)
        let dirty_text6 = "Text with <| incomplete token";
        let cleaned6 = ModalOcrClient::clean_ocr_text(dirty_text6);
        assert_eq!(cleaned6, "Text with  incomplete token");
    }
}
