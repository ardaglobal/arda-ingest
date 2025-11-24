use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use surrealdb::engine::any::Any;
use surrealdb::Surreal;
use tracing::{debug, error, info};

use crate::services::modal_embedding::ModalEmbeddingClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    pub document_id: String,
    pub chunk_index: usize,
    pub chunk_text: String,
    pub similarity_score: f64,
    pub metadata: ChunkMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkMetadata {
    pub model_version: Option<String>,
    pub processing_time_ms: Option<f64>,
    pub page_number: Option<u32>,
    pub char_count: usize,
}

#[derive(Clone)]
pub struct SemanticSearchService {
    db: Surreal<Any>,
    embedding_client: ModalEmbeddingClient,
}

impl SemanticSearchService {
    pub fn new(db: Surreal<Any>, embedding_client: ModalEmbeddingClient) -> Self {
        Self {
            db,
            embedding_client,
        }
    }

    pub async fn search(
        &self,
        document_id: &str,
        query: &str,
        top_k: usize,
    ) -> Result<Vec<SearchResult>> {
        debug!(
            "Performing semantic search for document {} with query: {}",
            document_id, query
        );

        // Generate embedding for the query
        let query_vector = self
            .embedding_client
            .embed(query)
            .await
            .context("Failed to generate query embedding")?;

        // Query SurrealDB for similar embeddings
        // Note: SurrealDB doesn't have native vector similarity yet, so we'll
        // fetch all embeddings for the document and compute cosine similarity
        let query = format!(
            r#"
            SELECT
                id,
                document_id,
                chunk_index,
                chunk_text,
                embedding_vector,
                metadata,
                created_at
            FROM documents_embeddings
            WHERE document_id = '{}'
            ORDER BY created_at
            "#,
            document_id
        );

        debug!("Executing SurrealDB query for embeddings: {}", query);
        let mut result = match self.db.query(&query).await {
            Ok(r) => {
                debug!("Query executed successfully");
                r
            }
            Err(e) => {
                error!("SurrealDB query failed with error: {:?}", e);
                return Err(anyhow::anyhow!("Failed to query embeddings: {:?}", e));
            }
        };

        debug!("Extracting records from query result...");

        #[derive(Debug, Deserialize)]
        struct EmbeddingRecord {
            #[serde(skip_deserializing)]
            #[allow(dead_code)]
            id: String,
            document_id: String,
            chunk_index: usize,
            chunk_text: String,
            embedding_vector: Vec<f64>,
            metadata: ChunkMetadata,
            #[serde(default)]
            #[allow(dead_code)]
            created_at: Option<chrono::DateTime<chrono::Utc>>,
        }

        let embeddings: Vec<EmbeddingRecord> = match result.take(0) {
            Ok(records) => {
                debug!("Successfully extracted embedding records");
                records
            }
            Err(e) => {
                error!("Failed to deserialize embedding records: {:?}", e);
                return Err(anyhow::anyhow!(
                    "Failed to extract embedding records: {:?}",
                    e
                ));
            }
        };

        debug!(
            "Retrieved {} embedding records from database",
            embeddings.len()
        );

        if embeddings.is_empty() {
            info!("No embeddings found for document {}", document_id);
            return Ok(vec![]);
        }

        info!(
            "Found {} embeddings for document {}, computing similarities...",
            embeddings.len(),
            document_id
        );

        // Compute cosine similarity for each embedding
        let mut results: Vec<SearchResult> = embeddings
            .into_iter()
            .map(|record| {
                let similarity = cosine_similarity(&query_vector, &record.embedding_vector);
                SearchResult {
                    id: format!("{}:{}", record.document_id, record.chunk_index),
                    document_id: record.document_id,
                    chunk_index: record.chunk_index,
                    chunk_text: record.chunk_text,
                    similarity_score: similarity,
                    metadata: record.metadata,
                }
            })
            .collect();

        // Sort by similarity descending and take top_k
        results.sort_by(|a, b| {
            b.similarity_score
                .partial_cmp(&a.similarity_score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        results.truncate(top_k);

        info!(
            "Found {} similar chunks for document {}, top similarity: {:.3}",
            results.len(),
            document_id,
            results.first().map(|r| r.similarity_score).unwrap_or(0.0)
        );

        Ok(results)
    }

    pub async fn get_all_chunks(&self, document_id: &str) -> Result<Vec<SearchResult>> {
        debug!("Fetching all chunks for document {}", document_id);

        let query = format!(
            r#"
            SELECT
                id,
                document_id,
                chunk_index,
                chunk_text,
                metadata
            FROM documents_embeddings
            WHERE document_id = '{}'
            ORDER BY chunk_index
            "#,
            document_id
        );

        let mut result = self
            .db
            .query(query)
            .await
            .context("Failed to query embeddings")?;

        #[derive(Debug, Deserialize)]
        struct EmbeddingRecord {
            #[serde(skip_deserializing)]
            #[allow(dead_code)]
            id: String,
            document_id: String,
            chunk_index: usize,
            chunk_text: String,
            metadata: ChunkMetadata,
        }

        let embeddings: Vec<EmbeddingRecord> = result
            .take(0)
            .context("Failed to extract embedding records")?;

        let results: Vec<SearchResult> = embeddings
            .into_iter()
            .map(|record| SearchResult {
                id: format!("{}:{}", record.document_id, record.chunk_index),
                document_id: record.document_id,
                chunk_index: record.chunk_index,
                chunk_text: record.chunk_text,
                similarity_score: 0.0, // No similarity calculation
                metadata: record.metadata,
            })
            .collect();

        info!(
            "Retrieved {} chunks for document {}",
            results.len(),
            document_id
        );

        Ok(results)
    }
}

// Compute cosine similarity between two vectors
fn cosine_similarity(a: &[f64], b: &[f64]) -> f64 {
    if a.len() != b.len() {
        return 0.0;
    }

    let dot_product: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let magnitude_a: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let magnitude_b: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();

    if magnitude_a == 0.0 || magnitude_b == 0.0 {
        return 0.0;
    }

    dot_product / (magnitude_a * magnitude_b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cosine_similarity_identical() {
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![1.0, 2.0, 3.0];
        let similarity = cosine_similarity(&a, &b);
        assert!((similarity - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_cosine_similarity_orthogonal() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![0.0, 1.0, 0.0];
        let similarity = cosine_similarity(&a, &b);
        assert!((similarity - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_cosine_similarity_opposite() {
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![-1.0, -2.0, -3.0];
        let similarity = cosine_similarity(&a, &b);
        assert!((similarity - (-1.0)).abs() < 1e-6);
    }
}
