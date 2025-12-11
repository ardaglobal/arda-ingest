use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Request payload for embedding endpoint (Modal format)
#[derive(Debug, Serialize, Clone)]
#[allow(dead_code)]
pub struct EmbeddingRequest {
    /// Texts to generate embeddings for (array expected by API)
    pub texts: Vec<String>,
}

/// Request payload for OpenAI-compatible embedding endpoint (Cloudflare Gateway)
#[derive(Debug, Serialize, Clone)]
pub struct OpenAIEmbeddingRequest {
    /// Model to use for embeddings
    #[allow(dead_code)]
    pub model: String,

    /// Text input(s) to generate embeddings for
    /// Can be a single string or array of strings
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<serde_json::Value>,

    /// Encoding format (defaults to "float")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub encoding_format: Option<String>,
}

impl OpenAIEmbeddingRequest {
    /// Create request for single text
    pub fn single(model: String, text: String) -> Self {
        Self {
            model,
            input: Some(serde_json::Value::String(text)),
            encoding_format: Some("float".to_string()),
        }
    }

    /// Create request for batch texts
    #[allow(dead_code)]
    pub fn batch(model: String, texts: Vec<String>) -> Self {
        Self {
            model,
            input: Some(serde_json::Value::Array(
                texts.into_iter().map(serde_json::Value::String).collect(),
            )),
            encoding_format: Some("float".to_string()),
        }
    }
}

/// Individual result from embedding API
#[derive(Debug, Deserialize, Clone)]
pub struct EmbeddingResult {
    /// The embedding vector
    pub embedding: Vec<f64>,

    /// Model used for this embedding
    #[serde(default)]
    pub model: Option<String>,

    /// Dimensions of the embedding
    #[serde(default)]
    #[allow(dead_code)]
    pub dimensions: Option<usize>,
}

/// Response from embedding endpoint
#[derive(Debug, Deserialize, Clone)]
#[allow(dead_code)]
pub struct EmbeddingResponse {
    /// Array of embedding results
    #[serde(default)]
    pub results: Option<Vec<EmbeddingResult>>,

    /// Model name/version used
    #[serde(default)]
    pub model: Option<String>,

    /// Processing time in milliseconds
    #[serde(default)]
    pub total_request_time_ms: Option<f64>,

    /// Batch size
    #[serde(default)]
    #[allow(dead_code)]
    pub batch_size: Option<usize>,

    /// Success flag (derived from presence of results)
    #[serde(default = "default_true")]
    #[allow(dead_code)]
    pub success: bool,

    /// Error message if request failed
    #[serde(default)]
    pub error: Option<String>,
}

fn default_true() -> bool {
    true
}

/// OpenAI-compatible embedding data object
#[derive(Debug, Deserialize, Clone)]
pub struct OpenAIEmbeddingData {
    /// Object type ("embedding")
    #[allow(dead_code)]
    pub object: String,

    /// Index in the list
    #[allow(dead_code)]
    pub index: usize,

    /// The embedding vector
    pub embedding: Vec<f64>,
}

/// OpenAI-compatible embedding response usage
#[derive(Debug, Deserialize, Clone)]
pub struct OpenAIEmbeddingUsage {
    /// Number of prompt tokens
    pub prompt_tokens: usize,

    /// Total tokens
    pub total_tokens: usize,
}

/// OpenAI-compatible embedding response
#[derive(Debug, Deserialize, Clone)]
pub struct OpenAIEmbeddingResponse {
    /// Object type ("list")
    #[allow(dead_code)]
    pub object: String,

    /// Array of embedding data
    pub data: Vec<OpenAIEmbeddingData>,

    /// Model used
    #[allow(dead_code)]
    pub model: String,

    /// Token usage information
    #[serde(default)]
    pub usage: Option<OpenAIEmbeddingUsage>,
}

/// Batch embedding request (for multiple text chunks)
#[derive(Debug, Serialize, Clone)]
pub struct BatchEmbeddingRequest {
    /// List of texts to embed
    pub texts: Vec<String>,
}

/// Batch embedding response
#[derive(Debug, Deserialize, Clone)]
#[allow(dead_code)]
pub struct BatchEmbeddingResponse {
    /// List of embedding results
    #[serde(default)]
    pub results: Option<Vec<EmbeddingResult>>,

    /// Model name/version used
    #[serde(default)]
    pub model: Option<String>,

    /// Total processing time in milliseconds
    #[serde(default)]
    pub total_request_time_ms: Option<f64>,

    /// Batch size
    #[serde(default)]
    #[allow(dead_code)]
    pub batch_size: Option<usize>,

    /// Success flag
    #[serde(default = "default_true")]
    #[allow(dead_code)]
    pub success: bool,

    /// Error message if success=false
    #[serde(default)]
    pub error: Option<String>,
}

/// Metadata associated with an embedding
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmbeddingMetadata {
    /// Model version used to generate embedding
    pub model_version: Option<String>,

    /// Processing time in milliseconds
    pub processing_time_ms: Option<f64>,

    /// Optional page number reference
    pub page_number: Option<u32>,

    /// Character count of the embedded text
    pub char_count: usize,
}

/// A chunk of text with its embedding vector
/// This is the structure stored in SurrealDB
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmbeddingChunk {
    /// Unique identifier for this embedding chunk
    pub id: String,

    /// Reference to the parent document
    pub document_id: String,

    /// Index/position of this chunk in the document
    pub chunk_index: usize,

    /// The actual text that was embedded
    pub chunk_text: String,

    /// The embedding vector (4096 dimensions)
    pub embedding_vector: Vec<f64>,

    /// Metadata about the embedding
    pub metadata: EmbeddingMetadata,

    /// When this embedding was created
    pub created_at: DateTime<Utc>,
}

impl EmbeddingChunk {
    /// Create a new embedding chunk
    pub fn new(
        document_id: String,
        chunk_index: usize,
        chunk_text: String,
        embedding_vector: Vec<f64>,
        metadata: EmbeddingMetadata,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            document_id,
            chunk_index,
            chunk_text,
            embedding_vector,
            metadata,
            created_at: Utc::now(),
        }
    }

    /// Get the dimensionality of the embedding vector
    pub fn dimensions(&self) -> usize {
        self.embedding_vector.len()
    }

    /// Validate that the embedding has the expected dimensions
    pub fn validate_dimensions(&self, expected: usize) -> bool {
        self.embedding_vector.len() == expected
    }
}

/// Result of batch embedding operation
#[derive(Debug, Clone)]
pub struct BatchEmbeddingResult {
    /// Successfully embedded chunks
    pub chunks: Vec<EmbeddingChunk>,

    /// Number of chunks processed
    pub total_chunks: usize,

    /// Number of successful embeddings
    pub successful: usize,

    /// Number of failed embeddings
    #[allow(dead_code)]
    pub failed: usize,

    /// Total processing time in milliseconds
    #[allow(dead_code)]
    pub processing_time_ms: f64,
}

impl BatchEmbeddingResult {
    /// Check if all chunks were successfully embedded
    #[allow(dead_code)]
    pub fn is_complete(&self) -> bool {
        self.failed == 0 && self.successful == self.total_chunks
    }

    /// Get the success rate as a percentage
    pub fn success_rate(&self) -> f64 {
        if self.total_chunks == 0 {
            0.0
        } else {
            (self.successful as f64 / self.total_chunks as f64) * 100.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_embedding_chunk_creation() {
        let chunk = EmbeddingChunk::new(
            "doc-123".to_string(),
            0,
            "Test text".to_string(),
            vec![0.1; 4096],
            EmbeddingMetadata {
                model_version: Some("qn-v1".to_string()),
                processing_time_ms: Some(100.0),
                page_number: Some(1),
                char_count: 9,
            },
        );

        assert_eq!(chunk.document_id, "doc-123");
        assert_eq!(chunk.chunk_index, 0);
        assert_eq!(chunk.dimensions(), 4096);
        assert!(chunk.validate_dimensions(4096));
        assert!(!chunk.validate_dimensions(1024));
    }

    #[test]
    fn test_batch_result_success_rate() {
        let result = BatchEmbeddingResult {
            chunks: vec![],
            total_chunks: 10,
            successful: 8,
            failed: 2,
            processing_time_ms: 1000.0,
        };

        assert_eq!(result.success_rate(), 80.0);
        assert!(!result.is_complete());

        let complete_result = BatchEmbeddingResult {
            chunks: vec![],
            total_chunks: 10,
            successful: 10,
            failed: 0,
            processing_time_ms: 1000.0,
        };

        assert!(complete_result.is_complete());
        assert_eq!(complete_result.success_rate(), 100.0);
    }
}
