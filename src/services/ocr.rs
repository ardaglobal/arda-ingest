use crate::{
    config::CloudflareAIGatewayConfig,
    error::AppError,
    models::pipeline::{OcrMetadata, OcrResult},
};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info};

/// OCR client using PaddleOCR-VL via Cloudflare AI Gateway
///
/// Converts PDF pages to images and processes them through PaddleOCR-VL
/// (PaddlePaddle/PaddleOCR-VL-0.9B) model hosted on DeepInfra, accessed
/// via Cloudflare AI Gateway for caching, rate limiting, and logging.
///
/// Uses a global semaphore to limit total concurrent requests across
/// all documents, preventing service overload during batch processing.
#[derive(Clone)]
pub struct OcrClient {
    client: Client,
    gateway_url: String,
    deepinfra_api_key: String,
    gateway_token: String,
    model: String,
    /// Global semaphore limiting total concurrent OCR API requests
    /// across all documents and all client instances
    global_request_limiter: Arc<Semaphore>,
}

/// OpenAI-compatible chat completion request for vision/OCR
#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    max_tokens: Option<i32>,
}

/// Chat message with multimodal content
#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: Vec<MessageContent>,
}

/// Message content (text or image)
#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum MessageContent {
    Text { text: String },
    ImageUrl { image_url: ImageUrl },
}

/// Image URL structure
#[derive(Debug, Serialize)]
struct ImageUrl {
    url: String,
}

/// OpenAI-compatible chat completion response
#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    #[allow(dead_code)]
    id: String,
    choices: Vec<Choice>,
    #[allow(dead_code)]
    usage: Option<Usage>,
}

/// Chat completion choice
#[derive(Debug, Deserialize)]
struct Choice {
    message: AssistantMessage,
    #[allow(dead_code)]
    finish_reason: String,
}

/// Assistant message
#[derive(Debug, Deserialize)]
struct AssistantMessage {
    content: String,
}

/// Token usage information
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct Usage {
    prompt_tokens: i32,
    completion_tokens: i32,
    total_tokens: i32,
}

impl OcrClient {
    /// Create a new OCR client using Cloudflare AI Gateway + PaddleOCR-VL
    pub fn new(config: CloudflareAIGatewayConfig) -> Self {
        // Global limit for concurrent OCR requests across ALL documents
        let max_concurrent_requests = std::env::var("MAX_CONCURRENT_OCR_REQUESTS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(100); // Default to 100 concurrent OCR requests (DeepInfra supports 200)

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(180)) // 3 minutes per page
            .build()
            .expect("Failed to build HTTP client");

        // Cloudflare AI Gateway URL for chat completions
        let gateway_url = format!(
            "https://{}/v1/{}/{}/compat/chat/completions",
            config.gateway_base_url, config.account_id, config.gateway_id
        );

        let model = config.ocr_model.clone();

        info!(
            "Initialized OCR client via Cloudflare AI Gateway: {} with model: {} (max concurrent requests: {})",
            gateway_url,
            model,
            max_concurrent_requests
        );

        Self {
            client,
            gateway_url,
            deepinfra_api_key: config.deepinfra_api_key,
            gateway_token: config.gateway_token,
            model,
            global_request_limiter: Arc::new(Semaphore::new(max_concurrent_requests)),
        }
    }

    /// Process a PDF document and extract text via OCR
    ///
    /// Converts each PDF page to an image and processes through PaddleOCR-VL
    /// via Cloudflare AI Gateway.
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
            "Processing document via PaddleOCR-VL (Cloudflare AI Gateway): {} ({} bytes)",
            filename,
            pdf_bytes.len()
        );

        // Convert PDF pages to images
        let page_images = Self::pdf_to_images(&pdf_bytes)?;
        let page_count = page_images.len();

        info!("Converted PDF to {} page images", page_count);

        // Process all pages in parallel using tokio tasks
        // Semaphore will limit actual concurrency based on MAX_CONCURRENT_OCR_REQUESTS
        let mut tasks = Vec::new();

        for (page_num, image_base64) in page_images.into_iter().enumerate() {
            let image = image_base64.clone();
            let client = self.client.clone();
            let gateway_url = self.gateway_url.clone();
            let deepinfra_api_key = self.deepinfra_api_key.clone();
            let gateway_token = self.gateway_token.clone();
            let model = self.model.clone();
            let limiter = self.global_request_limiter.clone();

            let task = tokio::spawn(async move {
                info!("Processing page {}/{}", page_num + 1, page_count);

                // Process OCR for this page
                let result = Self::process_single_page_ocr(
                    &client,
                    &gateway_url,
                    &deepinfra_api_key,
                    &gateway_token,
                    &model,
                    &limiter,
                    &image,
                )
                .await;

                (page_num, result)
            });

            tasks.push(task);
        }

        // Wait for all tasks to complete
        let results = futures::future::join_all(tasks).await;

        // Collect results in order
        let mut all_text = vec![String::new(); page_count];
        for task_result in results {
            let (page_num, ocr_result) = task_result.map_err(|e| {
                error!("Task join error: {}", e);
                AppError::InternalError(format!("Task execution failed: {}", e))
            })?;

            let page_text = ocr_result?;
            all_text[page_num] = format!("--- Page {} ---\n{}", page_num + 1, page_text);
        }

        // Combine all pages
        let full_text = all_text.join("\n\n");

        info!(
            "OCR completed: {} pages, {} characters extracted",
            page_count,
            full_text.len()
        );

        Ok(OcrResult {
            text: full_text,
            metadata: OcrMetadata {
                page_count: Some(page_count),
                language: None,
                confidence: None,
                processing_time_ms: None,
                model_version: Some(self.model.clone()),
                warnings: Vec::new(),
            },
        })
    }

    /// Convert PDF bytes to a vector of base64-encoded PNG images (one per page)
    /// Uses pdf2image library (wraps pdftoppm) for PDF rasterization
    fn pdf_to_images(pdf_bytes: &[u8]) -> Result<Vec<String>, AppError> {
        use image::ImageFormat;
        use pdf2image::{RenderOptionsBuilder, PDF};
        use std::fs;
        use std::io::Cursor;

        info!("Converting PDF to images using pdf2image");

        // Validate PDF bytes
        if pdf_bytes.is_empty() {
            error!("PDF bytes are empty");
            return Err(AppError::ValidationError("PDF file is empty".to_string()));
        }

        debug!("PDF bytes length: {}", pdf_bytes.len());

        // Write PDF to temporary file (pdf2image requires file path)
        let temp_dir = std::env::temp_dir();
        let temp_pdf = temp_dir.join(format!("ocr_{}.pdf", uuid::Uuid::new_v4()));

        debug!("Temp PDF path: {:?}", temp_pdf);

        fs::write(&temp_pdf, pdf_bytes).map_err(|e| {
            error!("Failed to write temporary PDF: {}", e);
            AppError::InternalError(format!("Failed to write PDF: {}", e))
        })?;

        // Verify file was written
        if !temp_pdf.exists() {
            error!(
                "Temporary PDF file does not exist after write: {:?}",
                temp_pdf
            );
            return Err(AppError::InternalError(
                "Failed to create temporary PDF file".to_string(),
            ));
        }

        debug!(
            "Temporary PDF written successfully, size: {} bytes",
            fs::metadata(&temp_pdf).map(|m| m.len()).unwrap_or(0)
        );

        // Load PDF - convert PathBuf to string for pdf2image
        let temp_pdf_str = temp_pdf.to_str().ok_or_else(|| {
            error!("Failed to convert temp PDF path to string: {:?}", temp_pdf);
            fs::remove_file(&temp_pdf).ok();
            AppError::InternalError("Invalid file path encoding".to_string())
        })?;

        debug!("Loading PDF from: {}", temp_pdf_str);

        let pdf = PDF::from_file(temp_pdf_str).map_err(|e| {
            error!("Failed to load PDF from {}: {}", temp_pdf_str, e);
            fs::remove_file(&temp_pdf).ok();
            AppError::ValidationError(format!("Invalid PDF document: {}", e))
        })?;

        // Render all pages at 150 DPI
        let render_options = RenderOptionsBuilder::default()
            .resolution(pdf2image::DPI::Uniform(150))
            .build()
            .map_err(|e| {
                error!("Failed to build render options: {}", e);
                fs::remove_file(&temp_pdf).ok();
                AppError::InternalError(format!("Failed to configure PDF rendering: {}", e))
            })?;

        let pages = pdf
            .render(pdf2image::Pages::All, render_options)
            .map_err(|e| {
                error!("Failed to render PDF pages: {}", e);
                fs::remove_file(&temp_pdf).ok();
                AppError::InternalError(format!("Failed to render PDF: {}", e))
            })?;

        // Clean up temp file
        fs::remove_file(&temp_pdf).ok();

        debug!("PDF has {} pages", pages.len());

        let mut images = Vec::new();

        // Convert each page to base64-encoded PNG
        for (page_index, page) in pages.into_iter().enumerate() {
            // Encode as PNG
            let mut png_bytes = Vec::new();
            page.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
                .map_err(|e| {
                    error!("Failed to encode page {} as PNG: {}", page_index + 1, e);
                    AppError::InternalError(format!("Failed to encode image: {}", e))
                })?;

            // Base64 encode
            let base64_image =
                base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png_bytes);

            debug!(
                "Converted page {} to PNG image ({} bytes, {} base64)",
                page_index + 1,
                png_bytes.len(),
                base64_image.len()
            );

            images.push(base64_image);
        }

        info!("Successfully converted {} pages to images", images.len());
        Ok(images)
    }

    /// Process a single page through PaddleOCR-VL (static method for parallel processing)
    async fn process_single_page_ocr(
        client: &Client,
        gateway_url: &str,
        deepinfra_api_key: &str,
        gateway_token: &str,
        model: &str,
        limiter: &Arc<Semaphore>,
        image_base64: &str,
    ) -> Result<String, AppError> {
        debug!("Waiting for global OCR request permit...");

        // Acquire global semaphore permit
        let _permit = limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global OCR request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        debug!("Acquired permit, sending request to PaddleOCR-VL");

        // Create data URL for image
        let image_url = format!("data:image/png;base64,{}", image_base64);

        // Create chat completion request
        let request = ChatCompletionRequest {
            model: model.to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: vec![
                    MessageContent::Text {
                        text: "Extract all text from this image. Return only the extracted text, no explanations.".to_string(),
                    },
                    MessageContent::ImageUrl {
                        image_url: ImageUrl { url: image_url },
                    },
                ],
            }],
            max_tokens: Some(16384), // PaddleOCR-VL supports 16K context window
        };

        // Send request via Cloudflare AI Gateway
        let response = client
            .post(gateway_url)
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {}", deepinfra_api_key))
            .header("cf-aig-authorization", format!("Bearer {}", gateway_token))
            .json(&request)
            .send()
            .await
            .map_err(|e| {
                error!("Failed to send OCR request: {}", e);
                AppError::ExternalApiError(format!("PaddleOCR-VL request failed: {}", e))
            })?;

        let status = response.status();

        match status {
            StatusCode::OK => {
                let chat_response: ChatCompletionResponse = response.json().await.map_err(|e| {
                    error!("Failed to parse OCR response: {}", e);
                    AppError::ExternalApiError(format!("Failed to parse response: {}", e))
                })?;

                if let Some(choice) = chat_response.choices.first() {
                    let text = &choice.message.content;
                    debug!("Extracted {} characters", text.len());
                    Ok(text.clone())
                } else {
                    error!("No choices in OCR response");
                    Err(AppError::ExternalApiError(
                        "No OCR result returned".to_string(),
                    ))
                }
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("OCR bad request (400): {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid OCR request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                let error_text = response.text().await.unwrap_or_default();
                error!("OCR unauthorized (401): {}", error_text);
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API keys".to_string(),
                ))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!("OCR request failed with status {}: {}", status, error_text);
                Err(AppError::ExternalApiError(format!(
                    "OCR failed: {}",
                    error_text
                )))
            }
        }
    }

    /// Process a single image through PaddleOCR-VL (convenience wrapper)
    #[allow(dead_code)]
    async fn process_image_ocr(&self, image_base64: &str) -> Result<String, AppError> {
        Self::process_single_page_ocr(
            &self.client,
            &self.gateway_url,
            &self.deepinfra_api_key,
            &self.gateway_token,
            &self.model,
            &self.global_request_limiter,
            image_base64,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ocr_client_creation() {
        let config = CloudflareAIGatewayConfig {
            gateway_token: "test_token".to_string(),
            deepinfra_api_key: "test_key".to_string(),
            account_id: "test_account".to_string(),
            gateway_id: "test_gateway".to_string(),
            embedding_model: "test_model".to_string(),
            ocr_model: "custom-deepinfra/PaddlePaddle/PaddleOCR-VL-0.9B".to_string(),
            gateway_base_url: "gateway.ai.cloudflare.com".to_string(),
        };

        let client = OcrClient::new(config);
        assert_eq!(
            client.model,
            "custom-deepinfra/PaddlePaddle/PaddleOCR-VL-0.9B"
        );
    }
}
