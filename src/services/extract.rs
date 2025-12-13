use crate::{
    config::NuExtractConfig,
    error::AppError,
    models::extraction::{
        DocumentInfo, ExtractionMetadata, ExtractionResult, ExtractionTemplate,
        GeneralExtractionSchema,
    },
};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info, warn};

/// NuExtract API client for structured semantic extraction
///
/// Calls the official NuExtract API at nuextract.ai to extract structured
/// information from preprocessed text based on a provided schema.
///
/// Uses a global semaphore to limit total concurrent requests across
/// all documents, preventing service overload during batch processing.
#[derive(Clone)]
pub struct ExtractClient {
    client: Client,
    base_url: String,
    project_id: String,
    api_key: String,
    /// Global semaphore limiting total concurrent extract API requests
    /// across all documents and all client instances
    global_request_limiter: Arc<Semaphore>,
}

/// Response from NuExtract API
#[derive(Debug, Deserialize)]
struct ExtractResponse {
    /// Extracted structured data matching the project schema
    result: serde_json::Value,

    /// Number of input tokens
    #[serde(rename = "inputTokens")]
    input_tokens: usize,

    /// Number of output tokens
    #[serde(rename = "outputTokens")]
    output_tokens: usize,

    /// Total tokens used
    #[serde(rename = "totalTokens")]
    total_tokens: usize,

    /// Log probabilities (optional)
    #[serde(default)]
    #[allow(dead_code)]
    logprobs: Option<f64>,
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
            "Initialized NuExtract API client: {}/projects/{}/extract (max concurrent requests: {})",
            config.base_url,
            config.project_id,
            max_concurrent_requests
        );

        Self {
            client,
            base_url: config.base_url,
            project_id: config.project_id,
            api_key: config.api_key,
            global_request_limiter: Arc::new(Semaphore::new(max_concurrent_requests)),
        }
    }

    /// Extract structured information from text using NuExtract with a JSON template
    ///
    /// # Arguments
    /// * `text` - Preprocessed text to extract from
    /// * `template_value` - Extraction schema as JSON Value (for document-specific schemas)
    ///
    /// # Returns
    /// ExtractionResult with structured data matching the template
    pub async fn extract_with_json_template(
        &self,
        text: &str,
        template_value: &Value,
    ) -> Result<ExtractionResult, AppError> {
        info!(
            "Extracting structured data from text ({} characters)",
            text.len()
        );

        info!("📋 Template structure:");
        if let Some(obj) = template_value.as_object() {
            info!("   Top-level keys: {:?}", obj.keys().collect::<Vec<_>>());

            // If there's a collateral_package, show its structure
            if let Some(collateral_pkg) = obj.get("collateral_package") {
                if let Some(pkg_obj) = collateral_pkg.as_object() {
                    info!("   collateral_package keys: {:?}", pkg_obj.keys().collect::<Vec<_>>());
                }
            }

            // Check for _context field
            if let Some(context) = obj.get("_context") {
                if let Some(context_str) = context.as_str() {
                    info!("   _context length: {} characters", context_str.len());
                    info!("   _context preview: {}...",
                        if context_str.len() > 100 {
                            &context_str[..100]
                        } else {
                            context_str
                        }
                    );
                } else {
                    info!("   _context: NOT a string (unexpected)");
                }
            } else {
                info!("   _context: NOT present");
            }
        }

        // Use the template Value directly
        let schema = template_value.clone();

        self.perform_extraction(text, schema).await
    }

    /// Extract structured information from text using NuExtract
    ///
    /// # Arguments
    /// * `text` - Preprocessed text to extract from
    /// * `template` - Extraction schema template (defines what to extract)
    ///
    /// # Returns
    /// ExtractionResult with structured data matching the template
    #[allow(dead_code)]
    pub async fn extract(
        &self,
        text: &str,
        template: &ExtractionTemplate,
    ) -> Result<ExtractionResult, AppError> {
        info!(
            "Extracting structured data from text ({} characters)",
            text.len()
        );

        debug!("Using extraction template: {:?}", template);

        // Serialize template to JSON
        let schema = serde_json::to_value(template).map_err(|e| {
            error!("Failed to serialize extraction template: {}", e);
            AppError::InternalError(format!("Template serialization failed: {}", e))
        })?;

        self.perform_extraction(text, schema).await
    }

    /// Internal method to perform the actual extraction with a schema Value
    async fn perform_extraction(
        &self,
        text: &str,
        _schema: Value, // Schema is ignored - must be pre-configured in NuExtract project
    ) -> Result<ExtractionResult, AppError> {
        info!("🔄 Starting NuExtract extraction");
        info!("   Text length: {} characters", text.len());
        info!("   Text preview (first 200 chars): {}",
            if text.len() > 200 {
                format!("{}...", &text[..200])
            } else {
                text.to_string()
            }
        );

        debug!("Waiting for global extract request permit...");

        // Acquire global semaphore permit to limit concurrent requests across all documents
        let _permit = self.global_request_limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        // Build NuExtract API endpoint URL
        let extract_url = format!("{}/projects/{}/extract", self.base_url, self.project_id);

        debug!("Acquired global extract request permit, sending POST request to NuExtract API");
        info!("   API endpoint: {}", extract_url);
        info!("   Project ID: {}", self.project_id);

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
            StatusCode::OK => {
                debug!("Extraction request successful");

                // Get raw response text first for debugging
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read NuExtract response: {}", e))
                })?;

                info!("NuExtract API raw response text:");
                info!("{}", "=".repeat(80));
                info!("{}", response_text);
                info!("{}", "=".repeat(80));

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
                    || (extracted_json.is_object() && extracted_json.as_object().unwrap().is_empty())
                    || (extracted_json.is_array() && extracted_json.as_array().unwrap().is_empty());

                if is_empty {
                    warn!("⚠️  NuExtract returned EMPTY result!");
                    warn!("   This likely means:");
                    warn!("   1. NuExtract project schema doesn't match the template structure");
                    warn!("   2. Or the text doesn't contain extractable information");
                    warn!("   3. Or NuExtract couldn't parse the template");
                    warn!("   Output tokens: {} (should be much higher for successful extraction)", extract_response.output_tokens);
                }

                // Log the raw extraction response for debugging
                info!("NuExtract extracted data:");
                info!("{}", "=".repeat(80));
                if let Ok(pretty_json) = serde_json::to_string_pretty(&extracted_json) {
                    info!("{}", pretty_json);
                } else {
                    info!("{:?}", extracted_json);
                }
                info!("{}", "=".repeat(80));

                // Parse the extraction result into our typed structure
                // If it doesn't match GeneralExtractionSchema (e.g., document-specific schema),
                // create a fallback with the raw JSON in additional_fields
                let extraction: GeneralExtractionSchema = match serde_json::from_value::<
                    GeneralExtractionSchema,
                >(
                    extracted_json.clone()
                ) {
                    Ok(schema) => {
                        info!(
                                "Extraction completed: {} parties, {} financial terms, {} responsibilities extracted",
                                schema.parties.len(),
                                schema.financial_terms.len(),
                                schema.responsibilities.len()
                            );
                        schema
                    }
                    Err(e) => {
                        warn!("Failed to parse extraction into typed schema, using raw value in additional_fields: {}", e);
                        // Fallback: create minimal GeneralExtractionSchema with raw data in additional_fields
                        GeneralExtractionSchema {
                            document_info: DocumentInfo {
                                document_type: extracted_json
                                    .get("doc_type")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string()),
                                title: None,
                                summary: None,
                                governing_law: extracted_json
                                    .get("governing_law")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string()),
                            },
                            parties: Vec::new(),
                            financial_terms: Vec::new(),
                            dates: Vec::new(),
                            responsibilities: Vec::new(),
                            covenants: extracted_json
                                .get("covenants")
                                .and_then(|v| serde_json::from_value(v.clone()).ok())
                                .unwrap_or_default(),
                            additional_fields: extracted_json,
                        }
                    }
                };

                if extraction.additional_fields.is_object()
                    && !extraction.additional_fields.as_object().unwrap().is_empty()
                {
                    info!("Using document-specific schema stored in additional_fields");
                }

                Ok(ExtractionResult {
                    extraction,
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

    /// Extract structured information from multiple text sections in batch (with JSON template)
    ///
    /// Processes each section independently and aggregates results.
    ///
    /// # Arguments
    /// * `sections` - Vector of preprocessed text sections
    /// * `template_value` - Extraction schema as JSON Value
    ///
    /// # Returns
    /// Vector of ExtractionResults, one per section
    pub async fn extract_batch_with_json_template(
        &self,
        sections: &[String],
        template_value: &Value,
    ) -> Result<Vec<ExtractionResult>, AppError> {
        self.extract_batch_with_json_template_and_progress::<fn(usize, usize)>(
            sections,
            template_value,
            None,
        )
        .await
    }

    /// Extract batch with progress callback
    pub async fn extract_batch_with_json_template_and_progress<F>(
        &self,
        sections: &[String],
        template_value: &Value,
        mut progress_callback: Option<F>,
    ) -> Result<Vec<ExtractionResult>, AppError>
    where
        F: FnMut(usize, usize) + Send,
    {
        info!("Batch extracting from {} sections", sections.len());

        let mut results = Vec::new();

        for (i, section) in sections.iter().enumerate() {
            debug!("Processing section {}/{}", i + 1, sections.len());

            match self
                .extract_with_json_template(section, template_value)
                .await
            {
                Ok(result) => {
                    results.push(result);
                }
                Err(e) => {
                    warn!("Failed to extract section {}: {}", i + 1, e);
                    // Continue with other sections even if one fails
                }
            }

            // Call progress callback after each section
            if let Some(ref mut callback) = progress_callback {
                callback(i + 1, sections.len());
            }
        }

        if results.is_empty() {
            error!("All extraction attempts failed");
            return Err(AppError::ExternalApiError(
                "All extraction attempts failed".to_string(),
            ));
        }

        info!(
            "Batch extraction completed: {}/{} sections successful",
            results.len(),
            sections.len()
        );

        Ok(results)
    }

    /// Extract structured information from multiple text sections in batch
    ///
    /// Processes each section independently and aggregates results.
    ///
    /// # Arguments
    /// * `sections` - Vector of preprocessed text sections
    /// * `template` - Extraction schema template
    ///
    /// # Returns
    /// Vector of ExtractionResults, one per section
    #[allow(dead_code)]
    pub async fn extract_batch(
        &self,
        sections: &[String],
        template: &ExtractionTemplate,
    ) -> Result<Vec<ExtractionResult>, AppError> {
        info!("Batch extracting from {} sections", sections.len());

        let mut results = Vec::new();

        for (i, section) in sections.iter().enumerate() {
            debug!("Processing section {}/{}", i + 1, sections.len());

            match self.extract(section, template).await {
                Ok(result) => {
                    results.push(result);
                }
                Err(e) => {
                    warn!("Failed to extract section {}: {}", i + 1, e);
                    // Continue with other sections even if one fails
                    // We could make this configurable (fail fast vs. best effort)
                }
            }
        }

        if results.is_empty() {
            error!("All extraction attempts failed");
            return Err(AppError::ExternalApiError(
                "All extraction attempts failed".to_string(),
            ));
        }

        info!(
            "Batch extraction completed: {}/{} sections successful",
            results.len(),
            sections.len()
        );

        Ok(results)
    }

    /// Extract structured information and return raw JSON Value (for custom schemas)
    ///
    /// Note: With NuExtract API, the schema must be pre-configured in the project settings.
    /// The schema parameter is ignored and kept only for API compatibility.
    ///
    /// # Arguments
    /// * `text` - Text to extract information from
    /// * `_schema` - Ignored (schema must be pre-configured in NuExtract project)
    ///
    /// # Returns
    /// Raw JSON Value containing the extracted data
    pub async fn extract_raw_json(&self, text: &str, _schema: Value) -> Result<Value, AppError> {
        info!(
            "Extracting structured data (raw JSON) from text ({} characters)",
            text.len()
        );

        debug!("Waiting for global extract request permit...");

        // Acquire global semaphore permit
        let _permit = self.global_request_limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        // Build NuExtract API endpoint URL
        let extract_url = format!("{}/projects/{}/extract", self.base_url, self.project_id);

        debug!("Acquired global extract request permit, sending POST request to NuExtract API");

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

        let status = response.status();
        debug!("Received response from NuExtract API: status={}", status);

        match status {
            StatusCode::OK => {
                debug!("Extraction request successful");

                // Get raw response text
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read NuExtract response: {}", e))
                })?;

                debug!("NuExtract raw response text: {}", response_text);

                // Parse the response
                let extract_response: ExtractResponse = serde_json::from_str(&response_text)
                    .map_err(|e| {
                        error!("Failed to parse extract response: {}", e);
                        error!("Response text was: {}", response_text);
                        AppError::ExternalApiError(format!(
                            "Failed to parse NuExtract API response: {}",
                            e
                        ))
                    })?;

                // The extracted data is in the "result" field
                let extracted_json = extract_response.result;

                // Log the extraction result
                if let Ok(pretty_json) = serde_json::to_string_pretty(&extracted_json) {
                    debug!("NuExtract extracted data:\n{}", pretty_json);
                }

                // Log token usage
                info!(
                    "NuExtract API token usage: {} input, {} output, {} total",
                    extract_response.input_tokens,
                    extract_response.output_tokens,
                    extract_response.total_tokens
                );

                Ok(extracted_json)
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_client_creation() {
        let config = NuExtractConfig {
            api_key: "test_api_key".to_string(),
            base_url: "https://nuextract.ai/api".to_string(),
            project_id: "test-project-id".to_string(),
        };

        let client = ExtractClient::new(config);
        assert_eq!(client.base_url, "https://nuextract.ai/api");
        assert_eq!(client.project_id, "test-project-id");
    }

    #[test]
    fn test_template_serialization() {
        let template = ExtractionTemplate::default_template();
        let json = serde_json::to_value(&template).unwrap();

        // Should be valid JSON
        assert!(json.is_object());

        // Should have the expected structure
        assert!(json.get("document_info").is_some());
        assert!(json.get("parties").is_some());
        assert!(json.get("financial_terms").is_some());
    }
}
