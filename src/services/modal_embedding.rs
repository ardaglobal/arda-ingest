use crate::{
    config::ModalConfig,
    error::AppError,
    models::embedding::{
        BatchEmbeddingRequest, BatchEmbeddingResponse, BatchEmbeddingResult, EmbeddingChunk,
        EmbeddingMetadata, EmbeddingRequest, EmbeddingResponse,
    },
};
use reqwest::{Client, StatusCode};
use tracing::{debug, error, info, warn};

/// Expected vector dimensions for the QN embedding model
pub const EXPECTED_EMBEDDING_DIMENSIONS: usize = 4096;

/// Modal embedding client for generating text embeddings
///
/// Calls the Modal-hosted QN embedding model to generate
/// 4096-dimensional vector embeddings for semantic search.
#[derive(Clone)]
pub struct ModalEmbeddingClient {
    client: Client,
    embedding_endpoint: String,
}

impl ModalEmbeddingClient {
    /// Create a new Modal embedding client
    pub fn new(config: ModalConfig) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(120)) // 2 minutes for embeddings
            .build()
            .expect("Failed to build HTTP client");

        info!(
            "Initialized Modal Embedding client: {}",
            config.embedding_endpoint
        );

        Self {
            client,
            embedding_endpoint: config.embedding_endpoint,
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

        let request_payload = EmbeddingRequest {
            texts: vec![text.to_string()],
        };

        debug!("Sending POST request to Modal embedding endpoint");

        let response = self
            .client
            .post(&self.embedding_endpoint)
            .header("Content-Type", "application/json")
            .json(&request_payload)
            .send()
            .await
            .map_err(|e| {
                error!(
                    "Failed to send embedding request to {}: {}",
                    self.embedding_endpoint, e
                );
                AppError::ExternalApiError(format!("Modal embedding request failed: {}", e))
            })?;

        let status = response.status();
        debug!("Received response from Modal embedding: status={}", status);

        match status {
            StatusCode::OK => {
                // Get raw response text first for debugging
                let response_text = response.text().await.map_err(|e| {
                    error!("Failed to read embedding response body: {}", e);
                    AppError::ExternalApiError(format!("Failed to read embedding response: {}", e))
                })?;

                info!("Embedding API raw response:");
                info!("{}", "=".repeat(80));
                info!("{}", response_text);
                info!("{}", "=".repeat(80));

                // Try to parse the response
                let embedding_response: EmbeddingResponse = serde_json::from_str(&response_text)
                    .map_err(|e| {
                        error!("Failed to parse embedding response: {}", e);
                        error!("Response text was: {}", response_text);
                        AppError::ExternalApiError(format!(
                            "Failed to parse Modal embedding response: {}",
                            e
                        ))
                    })?;

                // Check for error in response
                if let Some(error_msg) = embedding_response.error {
                    error!("Embedding generation failed: {}", error_msg);
                    return Err(AppError::ExternalApiError(format!(
                        "Embedding failed: {}",
                        error_msg
                    )));
                }

                // Extract results
                let results = embedding_response.results.ok_or_else(|| {
                    error!("No results in response");
                    AppError::ExternalApiError("No results returned from API".to_string())
                })?;

                // Get the first result (we only sent one text)
                let result = results.into_iter().next().ok_or_else(|| {
                    error!("Empty results array in response");
                    AppError::ExternalApiError("Empty results array".to_string())
                })?;

                let embedding = result.embedding;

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

                if let Some(processing_time) = embedding_response.total_request_time_ms {
                    debug!("Processing time: {:.2}ms", processing_time);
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
                    "Unauthorized: Check Modal API key".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Embedding server error (500): {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Modal embedding server error (500): {}",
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
                        model_version: Some("qn-v1".to_string()),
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

    /// Health check for embedding endpoint
    #[allow(dead_code)]
    pub async fn health_check(&self) -> Result<(), AppError> {
        debug!("Performing health check on Modal embedding endpoint");

        let response = self
            .client
            .get(&self.embedding_endpoint)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| {
                error!("Health check failed: {}", e);
                AppError::ExternalApiError(format!("Embedding endpoint unreachable: {}", e))
            })?;

        if response.status().is_success() || response.status() == StatusCode::METHOD_NOT_ALLOWED {
            info!("Modal embedding endpoint is healthy");
            Ok(())
        } else {
            error!("Health check failed with status: {}", response.status());
            Err(AppError::ExternalApiError(format!(
                "Embedding endpoint unhealthy: {}",
                response.status()
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedding_client_creation() {
        let config = ModalConfig {
            ocr_endpoint: "https://test.modal.run/ocr".to_string(),
            extract_endpoint: "https://test.modal.run/extract".to_string(),
            embedding_endpoint: "https://test.modal.run/embed".to_string(),
            ocr_health_endpoint: "https://test.modal.run/ocr-health".to_string(),
            extract_health_endpoint: "https://test.modal.run/extract-health".to_string(),
            embedding_health_endpoint: "https://test.modal.run/embed-health".to_string(),
        };

        let client = ModalEmbeddingClient::new(config);
        assert_eq!(client.embedding_endpoint, "https://test.modal.run/embed");
    }

    #[test]
    fn test_expected_dimensions() {
        assert_eq!(EXPECTED_EMBEDDING_DIMENSIONS, 4096);
    }
}
