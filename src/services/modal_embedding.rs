use crate::{
    config::CloudflareAIGatewayConfig,
    error::AppError,
    models::embedding::{
        BatchEmbeddingRequest, BatchEmbeddingResponse, BatchEmbeddingResult, EmbeddingChunk,
        EmbeddingMetadata, OpenAIEmbeddingRequest, OpenAIEmbeddingResponse,
    },
};
use reqwest::{Client, StatusCode};
use tracing::{debug, error, info, warn};

/// Expected vector dimensions for the Qwen embedding model
pub const EXPECTED_EMBEDDING_DIMENSIONS: usize = 4096;

/// Embedding client using Cloudflare AI Gateway with DeepInfra
///
/// Routes requests through Cloudflare AI Gateway to DeepInfra's
/// Qwen/Qwen3-Embedding-8B model (4096 dimensions) for semantic search.
/// Benefits from gateway caching, rate limiting, and logging.
#[derive(Clone)]
pub struct ModalEmbeddingClient {
    client: Client,
    embedding_endpoint: String,
    gateway_token: String,
    deepinfra_api_key: String,
    model: String,
}

impl ModalEmbeddingClient {
    /// Create a new embedding client using Cloudflare AI Gateway
    pub fn new(config: CloudflareAIGatewayConfig) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(120)) // 2 minutes for embeddings
            .build()
            .expect("Failed to build HTTP client");

        // Construct Cloudflare AI Gateway endpoint for embeddings
        let embedding_endpoint = format!(
            "https://{}/v1/{}/{}/custom-deepinfra/embeddings",
            config.gateway_base_url, config.account_id, config.gateway_id
        );

        info!(
            "Initialized Embedding client via Cloudflare AI Gateway: {}",
            embedding_endpoint
        );
        info!("Using embedding model: {}", config.embedding_model);

        Self {
            client,
            embedding_endpoint,
            gateway_token: config.gateway_token,
            deepinfra_api_key: config.deepinfra_api_key,
            model: config.embedding_model,
        }
    }

    /// Generate embedding for a single text
    ///
    /// # Arguments
    /// * `text` - Text to generate embedding for
    ///
    /// # Returns
    /// Embedding vector (4096 dimensions)
    pub async fn embed(&self, text: &str) -> Result<Vec<f64>, AppError> {
        info!("Generating embedding for text ({} characters)", text.len());

        // Create OpenAI-compatible request
        let request_payload = OpenAIEmbeddingRequest::single(self.model.clone(), text.to_string());

        debug!("Sending POST request to Cloudflare AI Gateway embedding endpoint");

        let response = self
            .client
            .post(&self.embedding_endpoint)
            .header("Content-Type", "application/json")
            .header(
                "Authorization",
                format!("Bearer {}", self.deepinfra_api_key),
            )
            .header(
                "cf-aig-authorization",
                format!("Bearer {}", self.gateway_token),
            )
            .json(&request_payload)
            .send()
            .await
            .map_err(|e| {
                error!(
                    "Failed to send embedding request to {}: {}",
                    self.embedding_endpoint, e
                );
                AppError::ExternalApiError(format!("Gateway embedding request failed: {}", e))
            })?;

        let status = response.status();
        debug!(
            "Received response from Gateway embedding: status={}",
            status
        );

        // Check for cache hit header
        if let Some(cache_status) = response.headers().get("cf-aig-cache-status") {
            if let Ok(status_str) = cache_status.to_str() {
                debug!("Cache status: {}", status_str);
            }
        }

        match status {
            StatusCode::OK => {
                // Get raw response text first for debugging
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read embedding response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read embedding response: {}", e))
                })?;

                debug!("Embedding API raw response:");
                debug!("{}", "=".repeat(80));
                debug!("{}", response_text);
                debug!("{}", "=".repeat(80));

                // Parse OpenAI-compatible response
                let embedding_response: OpenAIEmbeddingResponse =
                    serde_json::from_str(&response_text).map_err(|e| {
                        error!("Failed to parse embedding response: {}", e);
                        error!("Response text was: {}", response_text);
                        AppError::ExternalApiError(format!(
                            "Failed to parse Gateway embedding response: {}",
                            e
                        ))
                    })?;

                // Get the first embedding from data array
                let embedding_data =
                    embedding_response.data.into_iter().next().ok_or_else(|| {
                        error!("Empty data array in response");
                        AppError::ExternalApiError("Empty data array".to_string())
                    })?;

                let embedding = embedding_data.embedding;

                // Validate dimensions
                let dimensions = embedding.len();
                if dimensions != EXPECTED_EMBEDDING_DIMENSIONS {
                    warn!(
                        "Unexpected embedding dimensions: got {}, expected {}",
                        dimensions, EXPECTED_EMBEDDING_DIMENSIONS
                    );
                }

                info!(
                    "Embedding generated successfully: {} dimensions",
                    dimensions
                );

                if let Some(usage) = embedding_response.usage {
                    debug!(
                        "Token usage: {} prompt tokens, {} total tokens",
                        usage.prompt_tokens, usage.total_tokens
                    );
                }

                Ok(embedding)
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Embedding bad request (400): {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid embedding request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Embedding unauthorized (401): {}", error_text);
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check DeepInfra API key or Gateway token".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Embedding server error (500): {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Gateway embedding server error (500): {}",
                    error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected embedding response status {}: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Generate embeddings for multiple text chunks in batch
    ///
    /// # Arguments
    /// * `document_id` - ID of the document these chunks belong to
    /// * `chunks` - Vector of text chunks to embed
    ///
    /// # Returns
    /// BatchEmbeddingResult with all embedded chunks
    pub async fn embed_batch(
        &self,
        document_id: &str,
        chunks: Vec<String>,
    ) -> Result<BatchEmbeddingResult, AppError> {
        let total_chunks = chunks.len();
        info!(
            "Batch embedding {} chunks for document {}",
            total_chunks, document_id
        );

        if chunks.is_empty() {
            return Ok(BatchEmbeddingResult {
                chunks: vec![],
                total_chunks: 0,
                successful: 0,
                failed: 0,
                processing_time_ms: 0.0,
            });
        }

        let start_time = std::time::Instant::now();
        let mut embedding_chunks = Vec::new();
        let mut successful = 0;
        let mut failed = 0;

        // Process chunks individually
        // TODO: If the API supports batch requests, update to send all chunks at once
        for (index, chunk_text) in chunks.iter().enumerate() {
            debug!("Embedding chunk {}/{}", index + 1, total_chunks);

            match self.embed(chunk_text).await {
                Ok(embedding_vector) => {
                    let metadata = EmbeddingMetadata {
                        model_version: Some(self.model.clone()),
                        processing_time_ms: None,
                        page_number: None, // Can be enhanced with page detection
                        char_count: chunk_text.len(),
                    };

                    let chunk = EmbeddingChunk::new(
                        document_id.to_string(),
                        index,
                        chunk_text.clone(),
                        embedding_vector,
                        metadata,
                    );

                    // Validate dimensions
                    if !chunk.validate_dimensions(EXPECTED_EMBEDDING_DIMENSIONS) {
                        warn!(
                            "Chunk {} has unexpected dimensions: {}",
                            index,
                            chunk.dimensions()
                        );
                    }

                    embedding_chunks.push(chunk);
                    successful += 1;
                }
                Err(e) => {
                    error!("Failed to embed chunk {}: {}", index, e);
                    failed += 1;
                }
            }
        }

        let processing_time_ms = start_time.elapsed().as_secs_f64() * 1000.0;

        info!(
            "Batch embedding completed: {}/{} successful, {:.2}ms total",
            successful, total_chunks, processing_time_ms
        );

        let result = BatchEmbeddingResult {
            chunks: embedding_chunks,
            total_chunks,
            successful,
            failed,
            processing_time_ms,
        };

        // If any chunks failed, return an error since embedding failures block the pipeline
        if failed > 0 {
            error!(
                "Embedding batch failed: {}/{} chunks failed",
                failed, total_chunks
            );
            return Err(AppError::ExternalApiError(format!(
                "Embedding batch incomplete: {}/{} chunks failed",
                failed, total_chunks
            )));
        }

        Ok(result)
    }

    /// Generate embeddings using batch API if supported
    ///
    /// This method attempts to use a batch embedding endpoint if available.
    /// Falls back to individual requests if batch endpoint is not available.
    #[allow(dead_code)]
    async fn embed_batch_api(
        &self,
        document_id: &str,
        chunks: Vec<String>,
    ) -> Result<BatchEmbeddingResult, AppError> {
        let total_chunks = chunks.len();
        info!(
            "Batch embedding {} chunks using batch API for document {}",
            total_chunks, document_id
        );

        let request_payload = BatchEmbeddingRequest {
            texts: chunks.clone(),
        };

        let response = self
            .client
            .post(&self.embedding_endpoint)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .send()
            .await
            .map_err(|e| {
                error!("Failed to send batch embedding request: {}", e);
                AppError::ExternalApiError(format!("Batch embedding request failed: {}", e))
            })?;

        let status = response.status();

        match status {
            StatusCode::OK => {
                let batch_response: BatchEmbeddingResponse =
                    response.json().await.map_err(|e| {
                        error!("Failed to parse batch embedding response: {}", e);
                        AppError::ExternalApiError(format!(
                            "Failed to parse batch embedding response: {}",
                            e
                        ))
                    })?;

                // Check for error
                if let Some(error_msg) = batch_response.error {
                    return Err(AppError::ExternalApiError(format!(
                        "Batch embedding failed: {}",
                        error_msg
                    )));
                }

                // Extract results
                let results = batch_response.results.ok_or_else(|| {
                    AppError::ExternalApiError("No results in batch response".to_string())
                })?;

                // Create EmbeddingChunks from batch response
                let mut embedding_chunks = Vec::new();
                for (index, (chunk_text, result)) in chunks.iter().zip(results.iter()).enumerate() {
                    let metadata = EmbeddingMetadata {
                        model_version: result.model.clone(),
                        processing_time_ms: batch_response.total_request_time_ms,
                        page_number: None,
                        char_count: chunk_text.len(),
                    };

                    let chunk = EmbeddingChunk::new(
                        document_id.to_string(),
                        index,
                        chunk_text.clone(),
                        result.embedding.clone(),
                        metadata,
                    );

                    embedding_chunks.push(chunk);
                }

                Ok(BatchEmbeddingResult {
                    total_chunks,
                    successful: embedding_chunks.len(),
                    failed: 0,
                    processing_time_ms: batch_response.total_request_time_ms.unwrap_or(0.0),
                    chunks: embedding_chunks,
                })
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Batch embedding failed with status {}: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Batch embedding failed: {}",
                    error_text
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedding_client_creation() {
        let config = CloudflareAIGatewayConfig {
            gateway_token: "test-token".to_string(),
            deepinfra_api_key: "test-key".to_string(),
            account_id: "test-account".to_string(),
            gateway_id: "test-gateway".to_string(),
            embedding_model: "Qwen/Qwen3-Embedding-8B".to_string(),
            ocr_model: "custom-deepinfra/PaddlePaddle/PaddleOCR-VL-0.9B".to_string(),
            gateway_base_url: "gateway.ai.cloudflare.com".to_string(),
        };

        let client = ModalEmbeddingClient::new(config);
        assert_eq!(
            client.embedding_endpoint,
            "https://gateway.ai.cloudflare.com/v1/test-account/test-gateway/custom-deepinfra/embeddings"
        );
        assert_eq!(client.model, "Qwen/Qwen3-Embedding-8B");
    }

    #[test]
    fn test_expected_dimensions() {
        assert_eq!(EXPECTED_EMBEDDING_DIMENSIONS, 4096);
    }
}
