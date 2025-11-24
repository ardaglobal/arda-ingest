use crate::{
    config::ModalConfig,
    error::AppError,
    models::extraction::{
        DocumentInfo, ExtractionMetadata, ExtractionResult, ExtractionTemplate,
        GeneralExtractionSchema,
    },
};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::Semaphore;
use tracing::{debug, error, info, warn};

/// Modal NuExtract client for structured semantic extraction
///
/// Calls the Modal-hosted NuExtract model to extract structured
/// information from preprocessed text based on a provided schema.
///
/// Uses a global semaphore to limit total concurrent requests across
/// all documents, preventing Modal service overload during batch processing.
#[derive(Clone)]
pub struct ModalExtractClient {
    client: Client,
    extract_endpoint: String,
    /// Global semaphore limiting total concurrent extract API requests
    /// across all documents and all client instances
    global_request_limiter: Arc<Semaphore>,
}

/// Request payload for NuExtract endpoint
#[derive(Debug, Serialize)]
struct ExtractRequest {
    /// Text to extract information from
    text: String,

    /// JSON schema template defining extraction structure
    template: serde_json::Value,
}

/// Response from NuExtract endpoint
#[derive(Debug, Deserialize)]
struct ExtractResponse {
    /// Extracted structured data (matches schema structure)
    /// Optional because Modal may return data in different formats
    #[serde(default)]
    extracted_data: Option<serde_json::Value>,

    /// Model name/version
    #[serde(default)]
    model: Option<String>,

    /// Processing time in milliseconds
    #[serde(default)]
    processing_time_ms: Option<f64>,

    /// Success flag
    #[serde(default)]
    #[allow(dead_code)]
    success: bool,

    /// Backend used (e.g., "vLLM")
    #[serde(default)]
    backend: Option<String>,

    /// Error message if success=false
    #[serde(default)]
    #[allow(dead_code)]
    error: Option<String>,
}

impl ModalExtractClient {
    /// Create a new Modal NuExtract client
    pub fn new(config: ModalConfig) -> Self {
        // Global limit for concurrent extract requests across ALL documents
        let max_concurrent_requests = std::env::var("MAX_CONCURRENT_EXTRACT_REQUESTS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(10); // Default to 10 total concurrent requests

        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(180)) // 3 minutes (increased from 2 to account for queueing)
            .build()
            .expect("Failed to build HTTP client");

        info!(
            "Initialized Modal NuExtract client: {} (max concurrent requests: {})",
            config.extract_endpoint, max_concurrent_requests
        );

        Self {
            client,
            extract_endpoint: config.extract_endpoint,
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

        debug!("Using JSON template for extraction");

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
        schema: Value,
    ) -> Result<ExtractionResult, AppError> {
        // Create request payload
        let request_payload = ExtractRequest {
            text: text.to_string(),
            template: schema,
        };

        debug!("Waiting for global extract request permit...");

        // Acquire global semaphore permit to limit concurrent requests across all documents
        let _permit = self.global_request_limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        debug!("Acquired global extract request permit, sending POST request to Modal NuExtract endpoint");

        // Send request to Modal NuExtract endpoint
        let response = self
            .client
            .post(&self.extract_endpoint)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .send()
            .await
            .map_err(|e| {
                error!(
                    "Failed to send extract request to {}: {}",
                    self.extract_endpoint, e
                );
                AppError::ExternalApiError(format!("Modal NuExtract request failed: {}", e))
            })?;

        // Note: _permit is automatically dropped here, releasing the semaphore

        let status = response.status();
        debug!("Received response from Modal NuExtract: status={}", status);

        match status {
            StatusCode::OK => {
                debug!("Extraction request successful");

                // Get raw response text first for debugging
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read NuExtract response: {}", e))
                })?;

                info!("NuExtract raw response text:");
                info!("{}", "=".repeat(80));
                info!("{}", response_text);
                info!("{}", "=".repeat(80));

                // Try to parse the response - now with flexible structure
                let extract_response: ExtractResponse = serde_json::from_str(&response_text)
                    .map_err(|e| {
                        error!("Failed to parse extract response as ExtractResponse: {}", e);
                        error!("Response text was: {}", response_text);
                        AppError::ExternalApiError(format!(
                            "Failed to parse Modal NuExtract response: {}",
                            e
                        ))
                    })?;

                // Determine where the extracted data is
                let extracted_json = if let Some(extracted_data) = extract_response.extracted_data {
                    // Standard format: { "extracted_data": {...} }
                    if let Some(raw_output) = extracted_data.get("raw_output") {
                        // If there's a raw_output field, parse it as JSON
                        let raw_str = raw_output.as_str().ok_or_else(|| {
                            AppError::ExternalApiError("raw_output is not a string".to_string())
                        })?;

                        // The model may output multiple JSON objects separated by special tokens
                        // Extract just the first complete JSON object
                        let cleaned = Self::extract_first_json(raw_str)?;

                        serde_json::from_str(&cleaned).map_err(|e| {
                            error!("Failed to parse raw_output JSON: {}", e);
                            AppError::ExternalApiError(format!("Failed to parse raw_output: {}", e))
                        })?
                    } else {
                        // Use extracted_data directly
                        extracted_data
                    }
                } else {
                    // No extracted_data field - try parsing entire response as data
                    info!("No 'extracted_data' field found, attempting to parse entire response as extracted data");

                    // Try to parse the raw response text as JSON data directly
                    match serde_json::from_str::<serde_json::Value>(&response_text) {
                        Ok(json_value) => {
                            // If it parsed, use it as the extracted data
                            info!("Successfully parsed response as direct JSON data");
                            json_value
                        }
                        Err(e) => {
                            error!("Failed to parse response as direct JSON: {}", e);
                            return Err(AppError::ExternalApiError(format!(
                                "Modal response has no 'extracted_data' field and cannot be parsed as JSON: {}",
                                e
                            )));
                        }
                    }
                };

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

                // Log metadata
                if let Some(model) = &extract_response.model {
                    info!("Model: {}", model);
                }
                if let Some(processing_time) = extract_response.processing_time_ms {
                    info!("Processing time: {:.2}ms", processing_time);
                }
                if let Some(backend) = &extract_response.backend {
                    info!("Backend: {}", backend);
                }

                Ok(ExtractionResult {
                    extraction,
                    source_text: text.to_string(),
                    metadata: ExtractionMetadata {
                        model_version: extract_response.model,
                        processing_time_ms: extract_response.processing_time_ms,
                        confidence: None, // NuExtract doesn't provide confidence scores
                        warnings: Vec::new(), // No warnings in this response format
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
                    "Unauthorized: Check Modal API key".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Extract server error (500): {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Modal NuExtract server error (500): {}",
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

    /// Health check for NuExtract endpoint
    #[allow(dead_code)]
    pub async fn health_check(&self) -> Result<(), AppError> {
        debug!("Performing health check on Modal NuExtract endpoint");

        let response = self
            .client
            .get(&self.extract_endpoint)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| {
                error!("Health check failed: {}", e);
                AppError::ExternalApiError(format!("NuExtract endpoint unreachable: {}", e))
            })?;

        if response.status().is_success() || response.status() == StatusCode::METHOD_NOT_ALLOWED {
            info!("Modal NuExtract endpoint is healthy");
            Ok(())
        } else {
            error!("Health check failed with status: {}", response.status());
            Err(AppError::ExternalApiError(format!(
                "NuExtract endpoint unhealthy: {}",
                response.status()
            )))
        }
    }

    /// Extract the first complete JSON object from a string that may contain
    /// multiple JSON objects separated by special tokens
    fn extract_first_json(raw_str: &str) -> Result<String, AppError> {
        // Find the first opening brace
        let start_idx = raw_str.find('{').ok_or_else(|| {
            AppError::ExternalApiError("No JSON object found in raw_output".to_string())
        })?;

        // Track brace depth to find the matching closing brace
        let mut depth = 0;
        let mut in_string = false;
        let mut escape_next = false;

        for (i, ch) in raw_str[start_idx..].char_indices() {
            if escape_next {
                escape_next = false;
                continue;
            }

            match ch {
                '\\' if in_string => escape_next = true,
                '"' => in_string = !in_string,
                '{' if !in_string => depth += 1,
                '}' if !in_string => {
                    depth -= 1;
                    if depth == 0 {
                        // Found the matching closing brace
                        let end_idx = start_idx + i + 1;
                        return Ok(raw_str[start_idx..end_idx].to_string());
                    }
                }
                _ => {}
            }
        }

        Err(AppError::ExternalApiError(
            "Incomplete JSON object in raw_output".to_string(),
        ))
    }

    /// Extract structured information and return raw JSON Value (for custom schemas)
    ///
    /// This method is useful when you want to extract data with a custom schema
    /// that doesn't match the GeneralExtractionSchema structure.
    ///
    /// # Arguments
    /// * `text` - Text to extract information from
    /// * `schema` - JSON schema template defining extraction structure
    ///
    /// # Returns
    /// Raw JSON Value containing the extracted data
    pub async fn extract_raw_json(&self, text: &str, schema: Value) -> Result<Value, AppError> {
        info!(
            "Extracting structured data (raw JSON) from text ({} characters)",
            text.len()
        );

        // Create request payload
        let request_payload = ExtractRequest {
            text: text.to_string(),
            template: schema,
        };

        debug!("Waiting for global extract request permit...");

        // Acquire global semaphore permit
        let _permit = self.global_request_limiter.acquire().await.map_err(|e| {
            error!("Failed to acquire global request limiter: {}", e);
            AppError::InternalError(format!("Semaphore error: {}", e))
        })?;

        debug!("Acquired global extract request permit, sending POST request to Modal NuExtract endpoint");

        // Send request to Modal NuExtract endpoint
        let response = self
            .client
            .post(&self.extract_endpoint)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .send()
            .await
            .map_err(|e| {
                error!(
                    "Failed to send extract request to {}: {}",
                    self.extract_endpoint, e
                );
                AppError::ExternalApiError(format!("Modal NuExtract request failed: {}", e))
            })?;

        let status = response.status();
        debug!("Received response from Modal NuExtract: status={}", status);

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
                            "Failed to parse Modal NuExtract response: {}",
                            e
                        ))
                    })?;

                // Handle the extracted_data field which may be direct JSON or contain raw_output string
                let extracted_json = if let Some(extracted_data) = extract_response.extracted_data {
                    if let Some(raw_output) = extracted_data.get("raw_output") {
                        // If there's a raw_output field, parse it as JSON
                        let raw_str = raw_output.as_str().ok_or_else(|| {
                            AppError::ExternalApiError("raw_output is not a string".to_string())
                        })?;

                        // Extract just the first complete JSON object
                        let cleaned = Self::extract_first_json(raw_str)?;

                        serde_json::from_str(&cleaned).map_err(|e| {
                            error!("Failed to parse raw_output JSON: {}", e);
                            AppError::ExternalApiError(format!("Failed to parse raw_output: {}", e))
                        })?
                    } else {
                        // Use extracted_data directly
                        extracted_data
                    }
                } else {
                    // No extracted_data field - try parsing entire response as data
                    info!("No 'extracted_data' field in second path, attempting to parse entire response as extracted data");

                    match serde_json::from_str::<serde_json::Value>(&response_text) {
                        Ok(json_value) => {
                            info!("Successfully parsed response as direct JSON data");
                            json_value
                        }
                        Err(e) => {
                            error!("Failed to parse response as direct JSON: {}", e);
                            return Err(AppError::ExternalApiError(format!(
                                "Modal response has no 'extracted_data' field and cannot be parsed as JSON: {}",
                                e
                            )));
                        }
                    }
                };

                // Log the extraction result
                if let Ok(pretty_json) = serde_json::to_string_pretty(&extracted_json) {
                    debug!("NuExtract extracted data:\n{}", pretty_json);
                }

                // Log metadata
                if let Some(model) = &extract_response.model {
                    debug!("Model: {}", model);
                }
                if let Some(processing_time) = extract_response.processing_time_ms {
                    debug!("Processing time: {:.2}ms", processing_time);
                }
                if let Some(backend) = &extract_response.backend {
                    debug!("Backend: {}", backend);
                }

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
                    "Unauthorized: Check Modal API key".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Extract server error (500): {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Modal NuExtract server error (500): {}",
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
        let config = ModalConfig {
            ocr_endpoint: "https://test.modal.run/ocr".to_string(),
            extract_endpoint: "https://test.modal.run/extract".to_string(),
            embedding_endpoint: "https://test.modal.run/embed".to_string(),
            ocr_health_endpoint: "https://test.modal.run/ocr-health".to_string(),
            extract_health_endpoint: "https://test.modal.run/extract-health".to_string(),
            embedding_health_endpoint: "https://test.modal.run/embed-health".to_string(),
        };

        let client = ModalExtractClient::new(config);
        assert_eq!(client.extract_endpoint, "https://test.modal.run/extract");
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
