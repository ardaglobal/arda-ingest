use crate::{
    config::ModalConfig,
    error::AppError,
    models::pipeline::{OcrMetadata, OcrResult},
};
use image::ImageFormat;
use pdfium_render::prelude::*;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info};

/// Modal OCR client for PaddleOCR-VL model
///
/// Sends PDF pages as images to Modal-hosted PaddleOCR-VL endpoint
/// using OpenAI-compatible chat completions API format.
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

/// OpenAI-compatible chat completion request for PaddleOCR
#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f32,
    max_tokens: u32,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: Vec<MessageContent>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MessageContent {
    #[serde(rename = "image_url")]
    ImageUrl { image_url: ImageUrl },
    Text { text: String },
}

#[derive(Debug, Serialize)]
struct ImageUrl {
    url: String,
}

/// OpenAI-compatible chat completion response from PaddleOCR
#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    id: String,
    object: String,
    created: u64,
    model: String,
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<Usage>,
}

/// Error response from Modal service (can come with HTTP 200)
#[derive(Debug, Deserialize)]
struct ErrorResponse {
    error: String,
    #[serde(default)]
    traceback: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    index: u32,
    message: AssistantMessage,
    finish_reason: String,
}

#[derive(Debug, Deserialize)]
struct AssistantMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct Usage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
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
            config.ocr_endpoint, max_concurrent_requests
        );

        Self {
            client,
            ocr_endpoint: config.ocr_endpoint,
            global_request_limiter: Arc::new(Semaphore::new(max_concurrent_requests)),
        }
    }

    /// Convert PDF pages to PNG images
    ///
    /// # Arguments
    /// * `pdf_bytes` - Raw PDF file bytes
    ///
    /// # Returns
    /// Vector of PNG image bytes (one per page)
    fn convert_pdf_to_png(pdf_bytes: &[u8]) -> Result<Vec<Vec<u8>>, AppError> {
        debug!("Converting PDF to PNG images...");

        // Initialize Pdfium
        let pdfium = Pdfium::new(
            Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./"))
                .or_else(|_| Pdfium::bind_to_system_library())
                .map_err(|e| {
                    error!("Failed to initialize Pdfium library: {}", e);
                    AppError::InternalError(format!("PDF library initialization failed: {}", e))
                })?,
        );

        // Load PDF document
        let document = pdfium
            .load_pdf_from_byte_slice(pdf_bytes, None)
            .map_err(|e| {
                error!("Failed to load PDF document: {}", e);
                AppError::ValidationError(format!("Invalid PDF document: {}", e))
            })?;

        let page_count = document.pages().len();
        debug!("PDF has {} pages", page_count);

        let mut png_images = Vec::new();

        // Convert each page to PNG
        for page_index in 0..page_count {
            let page = document.pages().get(page_index).map_err(|e| {
                error!("Failed to get page {}: {}", page_index, e);
                AppError::InternalError(format!("Failed to get PDF page: {}", e))
            })?;

            // Render page to bitmap at 300 DPI for good OCR quality
            let render_config = PdfRenderConfig::new()
                .set_target_width(2550) // 8.5" at 300 DPI
                .set_maximum_height(3300) // 11" at 300 DPI
                .rotate_if_landscape(PdfPageRenderRotation::Degrees90, true);

            let bitmap = page.render_with_config(&render_config).map_err(|e| {
                error!("Failed to render page {} to bitmap: {}", page_index, e);
                AppError::InternalError(format!("Failed to render PDF page: {}", e))
            })?;

            // Convert bitmap to PNG bytes
            let image = bitmap.as_image();
            let mut png_bytes = Vec::new();
            let mut cursor = Cursor::new(&mut png_bytes);

            image
                .write_to(&mut cursor, ImageFormat::Png)
                .map_err(|e| {
                    error!("Failed to encode page {} as PNG: {}", page_index, e);
                    AppError::InternalError(format!("Failed to encode PNG: {}", e))
                })?;

            debug!("Page {} converted to PNG ({} bytes)", page_index, png_bytes.len());
            png_images.push(png_bytes);
        }

        info!("Successfully converted {} PDF pages to PNG images", page_count);
        Ok(png_images)
    }

    /// Process a PDF document and extract text via OCR using PaddleOCR-VL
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
            "Processing document via PaddleOCR-VL: {} ({} bytes)",
            filename,
            pdf_bytes.len()
        );

        debug!(
            "Request details: endpoint={}, filename={}",
            self.ocr_endpoint, filename
        );

        // Convert PDF to PNG images (one per page)
        let png_images = Self::convert_pdf_to_png(&pdf_bytes)?;
        let page_count = png_images.len();

        info!("Processing {} pages...", page_count);

        // Process each page and collect results
        let mut all_text = Vec::new();
        let mut total_processing_time = 0.0f64;

        for (page_index, png_bytes) in png_images.iter().enumerate() {
            debug!("Processing page {}/{}...", page_index + 1, page_count);

            let page_result = self.process_single_image(png_bytes, page_index).await?;

            all_text.push(page_result.text);

            // Track processing time if available
            if let Some(proc_time) = page_result.metadata.processing_time_ms {
                total_processing_time += proc_time;
            }
        }

        // Combine all page text with page separators
        let combined_text = all_text.join("\n\n--- Page Break ---\n\n");

        info!(
            "OCR completed for {}: {} pages, {} characters total",
            filename,
            page_count,
            combined_text.len()
        );

        Ok(OcrResult {
            text: combined_text,
            metadata: OcrMetadata {
                page_count: Some(page_count),
                language: None,
                confidence: None,
                processing_time_ms: Some(total_processing_time),
                model_version: Some("PaddlePaddle/PaddleOCR-VL".to_string()),
                warnings: vec![],
            },
        })
    }

    /// Process a single PNG image via OCR
    ///
    /// # Arguments
    /// * `png_bytes` - PNG image bytes
    /// * `page_index` - Page number (for logging)
    ///
    /// # Returns
    /// OCR result with extracted text
    async fn process_single_image(
        &self,
        png_bytes: &[u8],
        page_index: usize,
    ) -> Result<OcrResult, AppError> {
        // Encode PNG to base64
        let png_base64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, png_bytes);

        debug!(
            "Page {} - Base64 encoded size: {} characters",
            page_index,
            png_base64.len()
        );

        // Create OpenAI-compatible chat completion request with PNG image
        let data_url = format!("data:image/png;base64,{}", png_base64);

        let request_payload = ChatCompletionRequest {
            model: "PaddlePaddle/PaddleOCR-VL".to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: vec![
                    MessageContent::ImageUrl {
                        image_url: ImageUrl {
                            url: data_url,
                        },
                    },
                    MessageContent::Text {
                        text: "OCR:".to_string(),
                    },
                ],
            }],
            temperature: 0.0,
            max_tokens: 16384, // Increased for longer documents
        };

        debug!("Waiting for global OCR request permit...");

        // Acquire global semaphore permit to limit concurrent requests across all documents
        let _permit = self.global_request_limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global OCR request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        info!("Acquired global OCR request permit, sending POST request to PaddleOCR endpoint");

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
                AppError::ExternalApiError(format!("PaddleOCR request failed: {}", e))
            })?;

        // Note: _permit is automatically dropped here, releasing the semaphore

        let status = response.status();
        debug!("Received response from PaddleOCR: status={}", status);

        match status {
            StatusCode::OK => {
                debug!("OCR request successful");

                // Get raw response text first for debugging
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read OCR response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read PaddleOCR response: {}", e))
                })?;

                debug!("Raw OCR response (first 500 chars): {}",
                    if response_text.len() > 500 { &response_text[..500] } else { &response_text }
                );

                // Check if this is an error response (Modal can return errors with HTTP 200)
                if let Ok(error_response) = serde_json::from_str::<ErrorResponse>(&response_text) {
                    error!("Modal OCR service returned error: {}", error_response.error);
                    if let Some(traceback) = &error_response.traceback {
                        debug!("Error traceback: {}", traceback);
                    }
                    return Err(AppError::ExternalApiError(format!(
                        "PaddleOCR processing failed: {}",
                        error_response.error
                    )));
                }

                // Parse as successful response
                let chat_response: ChatCompletionResponse = serde_json::from_str(&response_text).map_err(|e| {
                    error!("Failed to parse OCR response: {}", e);
                    error!("Response was: {}", if response_text.len() > 2000 {
                        format!("{}... (truncated, total length: {})", &response_text[..2000], response_text.len())
                    } else {
                        response_text.clone()
                    });
                    AppError::ExternalApiError(format!("Failed to parse PaddleOCR response: {}", e))
                })?;

                // Extract text from the first choice
                if chat_response.choices.is_empty() {
                    return Err(AppError::ExternalApiError(
                        "PaddleOCR response contains no choices".to_string(),
                    ));
                }

                let extracted_text = &chat_response.choices[0].message.content;

                // Clean up the OCR text to remove special tokens
                let cleaned_text = Self::clean_ocr_text(extracted_text);

                info!(
                    "OCR completed: {} characters extracted (cleaned: {}), model: {}",
                    extracted_text.len(),
                    cleaned_text.len(),
                    chat_response.model
                );

                // Log token usage if available
                if let Some(usage) = &chat_response.usage {
                    debug!(
                        "Token usage: prompt={}, completion={}, total={}",
                        usage.prompt_tokens, usage.completion_tokens, usage.total_tokens
                    );
                }

                Ok(OcrResult {
                    text: cleaned_text,
                    metadata: OcrMetadata {
                        page_count: None, // PaddleOCR doesn't provide page count in response
                        language: None,   // Not provided in OpenAI format
                        confidence: None, // Not provided in OpenAI format
                        processing_time_ms: None, // Could calculate from created timestamp if needed
                        model_version: Some(chat_response.model.clone()),
                        warnings: vec![],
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

    /// Clean OCR text by removing special tokens and artifacts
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
