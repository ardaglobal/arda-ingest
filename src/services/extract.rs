use crate::{
    config::NuExtractConfig,
    error::AppError,
    models::extraction::{ExtractionMetadata, ExtractionResult},
};
use futures::future::join_all;
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info, warn};

/// NuExtract API client for structured semantic extraction
///
/// Calls the official NuExtract API at nuextract.ai to extract structured
/// information from preprocessed text. The extraction schema is pre-configured
/// in the NuExtract project (not sent with API requests).
///
/// Uses a global semaphore to limit total concurrent requests across
/// all documents, preventing service overload during batch processing.
#[derive(Clone)]
pub struct ExtractClient {
    client: Client,
    base_url: String,
    api_key: String,
    /// Global semaphore limiting total concurrent extract API requests
    /// across all documents and all client instances
    global_request_limiter: Arc<Semaphore>,
}

/// Response from NuExtract API
#[derive(Debug, Deserialize)]
struct ExtractResponse {
    /// Extracted structured data matching the project schema
    result: Value,

    /// Number of input tokens
    #[serde(rename = "inputTokens")]
    input_tokens: usize,

    /// Number of output tokens
    #[serde(rename = "outputTokens")]
    output_tokens: usize,

    /// Total tokens used
    #[serde(rename = "totalTokens")]
    total_tokens: usize,
}

impl ExtractClient {
    /// Create a new NuExtract API client
    pub fn new(config: NuExtractConfig) -> Self {
        // Global limit for concurrent extract requests across ALL documents
        let max_concurrent_requests = std::env::var("MAX_CONCURRENT_EXTRACT_REQUESTS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10); // Default to 10 total concurrent requests

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(180)) // 3 minutes for extraction
            .build()
            .expect("Failed to build HTTP client");

        info!(
            "Initialized NuExtract API client: {} (max concurrent requests: {})",
            config.base_url, max_concurrent_requests
        );

        Self {
            client,
            base_url: config.base_url,
            api_key: config.api_key,
            global_request_limiter: Arc::new(Semaphore::new(max_concurrent_requests)),
        }
    }

    /// Extract structured information from text using NuExtract project
    ///
    /// POSTs raw text to the NuExtract API and returns the extracted JSON.
    /// The extraction schema is pre-configured in the NuExtract project.
    ///
    /// # Arguments
    /// * `text` - Preprocessed text to extract from
    /// * `project_id` - NuExtract project ID (determines extraction schema)
    ///
    /// # Returns
    /// ExtractionResult with raw JSON matching the project's schema
    pub async fn extract(
        &self,
        text: &str,
        project_id: &str,
    ) -> Result<ExtractionResult, AppError> {
        info!(
            "Extracting structured data from text ({} characters) using project: {}",
            text.len(),
            project_id
        );

        debug!("Waiting for global extract request permit...");

        // Acquire global semaphore permit to limit concurrent requests across all documents
        let _permit = self.global_request_limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        // Build NuExtract API endpoint URL
        let extract_url = format!("{}/projects/{}/extract", self.base_url, project_id);

        debug!(
            "Acquired global extract request permit, sending POST request to NuExtract API: {}",
            extract_url
        );

        // Send request to NuExtract API with text/plain content type
        let response = self
            .client
            .post(&extract_url)
            .header("Content-Type", "text/plain")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .body(text.to_string())
            .send()
            .await
            .map_err(|e| {
                error!("Failed to send extract request to {}: {}", extract_url, e);
                AppError::ExternalApiError(format!("NuExtract API request failed: {}", e))
            })?;

        // Note: _permit is automatically dropped here, releasing the semaphore

        let status = response.status();
        debug!("Received response from NuExtract API: status={}", status);

        match status {
            StatusCode::OK | StatusCode::PARTIAL_CONTENT => {
                if status == StatusCode::PARTIAL_CONTENT {
                    warn!("⚠️  NuExtract returned 206 Partial Content");
                    warn!("   This usually means the section was too large or couldn't be fully processed");
                    warn!("   Extraction may be incomplete");
                }

                // Get raw response text
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read NuExtract response: {}", e))
                })?;

                info!("NuExtract API raw response preview (first 500 chars):");
                let preview = if response_text.len() > 500 {
                    &response_text[..500]
                } else {
                    &response_text
                };
                info!("{}", preview);

                // Parse the NuExtract API response
                let extract_response: ExtractResponse = serde_json::from_str(&response_text)
                    .map_err(|e| {
                        error!("Failed to parse extract response as ExtractResponse: {}", e);
                        error!("Response text was: {}", response_text);
                        AppError::ExternalApiError(format!(
                            "Failed to parse NuExtract API response: {}",
                            e
                        ))
                    })?;

                // Log token usage
                info!(
                    "NuExtract API token usage: {} input, {} output, {} total",
                    extract_response.input_tokens,
                    extract_response.output_tokens,
                    extract_response.total_tokens
                );

                // The extracted data is in the "result" field
                let extracted_json = extract_response.result;

                // Check if result is empty and warn
                let is_empty = extracted_json.is_null()
                    || (extracted_json.is_object()
                        && extracted_json.as_object().unwrap().is_empty())
                    || (extracted_json.is_array() && extracted_json.as_array().unwrap().is_empty());

                if is_empty {
                    warn!("⚠️  NuExtract returned EMPTY result!");
                    warn!("   This likely means:");
                    warn!("   1. NuExtract project schema doesn't match the document content");
                    warn!("   2. Or the text doesn't contain extractable information");
                    warn!(
                        "   Output tokens: {} (should be higher for successful extraction)",
                        extract_response.output_tokens
                    );
                }

                // Log the extraction result
                if let Ok(pretty_json) = serde_json::to_string_pretty(&extracted_json) {
                    debug!("NuExtract extracted data:\n{}", pretty_json);
                }

                Ok(ExtractionResult {
                    extraction: extracted_json,
                    source_text: text.to_string(),
                    metadata: ExtractionMetadata {
                        model_version: None,      // NuExtract API doesn't return model version
                        processing_time_ms: None, // NuExtract API doesn't return processing time
                        confidence: None,         // NuExtract doesn't provide confidence scores
                        warnings: Vec::new(),     // No warnings in this response format
                    },
                })
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Extract bad request (400): {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid extraction request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Extract unauthorized (401): {}", error_text);
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check NuExtract API key".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Extract server error (500): {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "NuExtract API server error (500): {}",
                    error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected extract response status {}: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Extract structured information from multiple text sections in parallel
    ///
    /// Processes all sections concurrently using async parallelism.
    /// The semaphore still controls the maximum number of concurrent API requests.
    /// Continues processing even if some sections fail.
    ///
    /// # Arguments
    /// * `sections` - Vector of preprocessed text sections
    /// * `project_id` - NuExtract project ID (determines extraction schema)
    ///
    /// # Returns
    /// Vector of ExtractionResults, one per successfully processed section
    pub async fn extract_batch(
        &self,
        sections: &[String],
        project_id: &str,
    ) -> Result<Vec<ExtractionResult>, AppError> {
        info!(
            "Parallel batch extracting from {} sections using project: {}",
            sections.len(),
            project_id
        );

        // Create futures for all sections (will execute in parallel)
        let futures: Vec<_> = sections
            .iter()
            .enumerate()
            .map(|(i, section)| {
                let client = self.clone();
                let section = section.clone();
                let project_id = project_id.to_string();
                let section_num = i + 1;
                let total_sections = sections.len();

                async move {
                    debug!(
                        "Starting extraction for section {}/{}",
                        section_num, total_sections
                    );
                    match client.extract(&section, &project_id).await {
                        Ok(result) => {
                            info!(
                                "✓ Section {}/{} extracted successfully",
                                section_num, total_sections
                            );
                            Ok(result)
                        }
                        Err(e) => {
                            warn!(
                                "✗ Failed to extract section {}/{}: {}",
                                section_num, total_sections, e
                            );
                            Err(e)
                        }
                    }
                }
            })
            .collect();

        // Execute all futures in parallel (semaphore in extract() limits concurrency)
        let results = join_all(futures).await;

        // Filter successful results
        let successful: Vec<ExtractionResult> =
            results.into_iter().filter_map(|r| r.ok()).collect();

        if successful.is_empty() {
            error!(
                "All extraction attempts failed for {} sections",
                sections.len()
            );
            return Err(AppError::ExternalApiError(
                "All extraction attempts failed".to_string(),
            ));
        }

        info!(
            "Parallel batch extraction completed: {}/{} sections successful",
            successful.len(),
            sections.len()
        );

        Ok(successful)
    }
}
