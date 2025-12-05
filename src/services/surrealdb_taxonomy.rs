use crate::{config::SurrealDbConfig, error::AppError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use surrealdb::{engine::any::Any, opt::auth::Root, Surreal};
use tracing::{debug, error, info};
use uuid::Uuid;

/// SurrealDB client for storing taxonomy structured JSON
///
/// This service stores the BAML-validated JSON from NuExtract in SurrealDB
/// for AI agents to query and analyze document insights.
#[allow(dead_code)]
#[derive(Clone)]
pub struct SurrealDbTaxonomyService {
    db: Surreal<Any>,
}

/// Taxonomy document stored in SurrealDB
///
/// This represents the complete BAML JSON along with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxonomyDocument {
    /// Unique identifier (matches the ID from ARDA Credit Server if available)
    pub id: String,

    /// Document type (credit_agreement, guaranty, etc.)
    pub document_type: String,

    /// Document ID from the source document
    pub document_id: String,

    /// Complete BAML-validated JSON from NuExtract
    pub structured_data: Value,

    /// Hash of the original document (PDF)
    pub document_hash: Option<String>,

    /// Timestamp when stored in SurrealDB
    pub created_at: DateTime<Utc>,

    /// Timestamp when last updated
    pub updated_at: DateTime<Utc>,

    /// Additional metadata for AI agent context
    pub metadata: Option<Value>,
}

/// Record ID returned from SurrealDB
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct RecordId {
    id: String,
}

impl SurrealDbTaxonomyService {
    /// Create a new SurrealDB taxonomy service
    pub async fn new(config: SurrealDbConfig) -> Result<Self, AppError> {
        info!(
            "Connecting to SurrealDB taxonomy database at {}",
            config.url
        );

        // Connect to SurrealDB using engine::any for flexible connection strings
        let db = surrealdb::engine::any::connect(&config.url)
            .await
            .map_err(|e| {
                error!("Failed to connect to SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB connection failed: {}", e))
            })?;

        // Select namespace and database
        db.use_ns(&config.namespace)
            .use_db(&config.database)
            .await
            .map_err(|e| {
                error!("Failed to use namespace/database: {}", e);
                AppError::InternalError(format!("SurrealDB namespace/database error: {}", e))
            })?;

        // Authenticate if credentials provided
        if let (Some(username), Some(password)) = (&config.username, &config.password) {
            db.signin(Root { username, password }).await.map_err(|e| {
                error!("Failed to authenticate with SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB authentication failed: {}", e))
            })?;

            info!(
                "Authenticated and connected to SurrealDB: namespace={}, database={}",
                config.namespace, config.database
            );
        } else {
            info!(
                "Connected to SurrealDB (no auth): namespace={}, database={}",
                config.namespace, config.database
            );
        }

        Ok(Self { db })
    }

    /// Store taxonomy structured JSON in SurrealDB
    ///
    /// # Arguments
    /// * `nuextract_json` - The BAML-validated JSON from NuExtract
    /// * `arda_record_id` - Optional ID from ARDA Credit Server (for linking)
    ///
    /// # Returns
    /// The SurrealDB record ID
    pub async fn store_taxonomy_json(
        &self,
        nuextract_json: &Value,
        arda_record_id: Option<String>,
    ) -> Result<String, AppError> {
        // Extract key fields from the JSON
        let document_type = nuextract_json
            .get("document_type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::ValidationError("Missing 'document_type' field".to_string()))?
            .to_string();

        let document_id = nuextract_json
            .get("document_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::ValidationError("Missing 'document_id' field".to_string()))?
            .to_string();

        let document_hash = nuextract_json
            .get("doc_hash")
            .or_else(|| nuextract_json.get("executed_pdf_hash"))
            .or_else(|| nuextract_json.get("doc_hash_fee_letter"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        info!(
            "Storing {} document in SurrealDB: {}",
            document_type, document_id
        );

        // Create the taxonomy document
        let now = Utc::now();
        let record_id = arda_record_id.unwrap_or_else(|| Uuid::new_v4().to_string());

        let taxonomy_doc = TaxonomyDocument {
            id: record_id.clone(),
            document_type: document_type.clone(),
            document_id: document_id.clone(),
            structured_data: nuextract_json.clone(),
            document_hash,
            created_at: now,
            updated_at: now,
            metadata: None,
        };

        // Insert into SurrealDB taxonomy_documents table
        let _created: Option<TaxonomyDocument> = self
            .db
            .create("taxonomy_documents")
            .content(taxonomy_doc)
            .await
            .map_err(|e| {
                error!("Failed to insert into SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB insert failed: {}", e))
            })?;

        info!(
            "Successfully stored {} document in SurrealDB with ID: {}",
            document_type, record_id
        );

        Ok(record_id)
    }

    /// Retrieve a taxonomy document by ID
    #[allow(dead_code)]
    pub async fn get_taxonomy_document(
        &self,
        id: &str,
    ) -> Result<Option<TaxonomyDocument>, AppError> {
        debug!("Retrieving taxonomy document: {}", id);

        let result: Option<TaxonomyDocument> = self
            .db
            .select(("taxonomy_documents", id))
            .await
            .map_err(|e| {
                error!("Failed to query SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB query failed: {}", e))
            })?;

        Ok(result)
    }

    /// Query taxonomy documents by type
    #[allow(dead_code)]
    pub async fn query_by_document_type(
        &self,
        document_type: &str,
        limit: Option<usize>,
    ) -> Result<Vec<TaxonomyDocument>, AppError> {
        debug!("Querying taxonomy documents by type: {}", document_type);

        let query = if let Some(limit) = limit {
            format!(
                "SELECT * FROM taxonomy_documents WHERE document_type = $type LIMIT {}",
                limit
            )
        } else {
            "SELECT * FROM taxonomy_documents WHERE document_type = $type".to_string()
        };

        let mut result = self
            .db
            .query(query)
            .bind(("type", document_type.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to query SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB query failed: {}", e))
            })?;

        let documents: Vec<TaxonomyDocument> = result.take(0).map_err(|e| {
            error!("Failed to parse query results: {}", e);
            AppError::InternalError(format!("SurrealDB result parsing failed: {}", e))
        })?;

        Ok(documents)
    }

    /// Search taxonomy documents by document_id
    #[allow(dead_code)]
    pub async fn search_by_document_id(
        &self,
        document_id: &str,
    ) -> Result<Vec<TaxonomyDocument>, AppError> {
        debug!("Searching for document_id: {}", document_id);

        let mut result = self
            .db
            .query("SELECT * FROM taxonomy_documents WHERE document_id = $doc_id")
            .bind(("doc_id", document_id.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to query SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB query failed: {}", e))
            })?;

        let documents: Vec<TaxonomyDocument> = result.take(0).map_err(|e| {
            error!("Failed to parse query results: {}", e);
            AppError::InternalError(format!("SurrealDB result parsing failed: {}", e))
        })?;

        Ok(documents)
    }

    /// Update metadata for a taxonomy document
    #[allow(dead_code)]
    pub async fn update_metadata(&self, id: &str, metadata: Value) -> Result<(), AppError> {
        debug!("Updating metadata for document: {}", id);

        let _updated: Option<TaxonomyDocument> = self
            .db
            .update(("taxonomy_documents", id))
            .merge(serde_json::json!({
                "metadata": metadata,
                "updated_at": Utc::now()
            }))
            .await
            .map_err(|e| {
                error!("Failed to update SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB update failed: {}", e))
            })?;

        info!("Successfully updated metadata for document: {}", id);

        Ok(())
    }

    /// Get all document types
    #[allow(dead_code)]
    pub async fn get_all_document_types(&self) -> Result<Vec<String>, AppError> {
        debug!("Retrieving all document types");

        let mut result = self
            .db
            .query("SELECT DISTINCT document_type FROM taxonomy_documents")
            .await
            .map_err(|e| {
                error!("Failed to query SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB query failed: {}", e))
            })?;

        #[derive(Deserialize)]
        struct TypeResult {
            document_type: String,
        }

        let types: Vec<TypeResult> = result.take(0).map_err(|e| {
            error!("Failed to parse query results: {}", e);
            AppError::InternalError(format!("SurrealDB result parsing failed: {}", e))
        })?;

        Ok(types.into_iter().map(|t| t.document_type).collect())
    }

    /// Count documents by type
    #[allow(dead_code)]
    pub async fn count_by_type(&self, document_type: &str) -> Result<usize, AppError> {
        debug!("Counting documents of type: {}", document_type);

        let mut result = self
            .db
            .query("SELECT count() as total FROM taxonomy_documents WHERE document_type = $type GROUP ALL")
            .bind(("type", document_type.to_string()))
            .await
            .map_err(|e| {
                error!("Failed to query SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB query failed: {}", e))
            })?;

        #[derive(Deserialize)]
        struct CountResult {
            total: usize,
        }

        let count_result: Option<CountResult> = result.take(0).map_err(|e| {
            error!("Failed to parse count results: {}", e);
            AppError::InternalError(format!("SurrealDB result parsing failed: {}", e))
        })?;

        Ok(count_result.map(|r| r.total).unwrap_or(0))
    }

    /// Query covenants from Credit Agreement documents
    ///
    /// This method extracts covenant arrays from Credit Agreement documents
    /// stored in SurrealDB. Useful for MCP tools that need to analyze covenant data.
    ///
    /// # Arguments
    /// * `document_id` - Optional document_id to filter by specific credit agreement
    /// * `covenant_type` - Optional covenant type to filter (Financial, Reporting, etc.)
    ///
    /// # Returns
    /// Vector of covenant objects with their source document information
    #[allow(dead_code)]
    pub async fn query_covenants(
        &self,
        document_id: Option<&str>,
        covenant_type: Option<&str>,
    ) -> Result<Vec<Value>, AppError> {
        info!("Querying covenants from Credit Agreement documents");

        // Build query based on filters
        let query = if let Some(_doc_id) = document_id {
            format!(
                "SELECT id, document_id, structured_data.covenants FROM taxonomy_documents \
                 WHERE document_type = 'credit_agreement' AND document_id = $doc_id"
            )
        } else {
            "SELECT id, document_id, structured_data.covenants FROM taxonomy_documents \
             WHERE document_type = 'credit_agreement'"
                .to_string()
        };

        let mut result = if let Some(doc_id) = document_id {
            self.db
                .query(query)
                .bind(("doc_id", doc_id.to_string()))
                .await
        } else {
            self.db.query(query).await
        }
        .map_err(|e| {
            error!("Failed to query covenants from SurrealDB: {}", e);
            AppError::InternalError(format!("Covenant query failed: {}", e))
        })?;

        #[derive(Deserialize)]
        struct CovenantQueryResult {
            id: String,
            document_id: String,
            covenants: Option<Vec<Value>>,
        }

        let results: Vec<CovenantQueryResult> = result.take(0).map_err(|e| {
            error!("Failed to parse covenant query results: {}", e);
            AppError::InternalError(format!("SurrealDB result parsing failed: {}", e))
        })?;

        // Flatten covenants and optionally filter by type
        let mut all_covenants = Vec::new();
        for doc_result in results {
            if let Some(covenants) = doc_result.covenants {
                for covenant in covenants {
                    // Filter by covenant_type if specified
                    if let Some(filter_type) = covenant_type {
                        if let Some(cov_type) =
                            covenant.get("covenant_type").and_then(|v| v.as_str())
                        {
                            if cov_type.eq_ignore_ascii_case(filter_type) {
                                // Add document context to covenant
                                let mut covenant_with_context = covenant.clone();
                                if let Some(obj) = covenant_with_context.as_object_mut() {
                                    obj.insert(
                                        "source_document_id".to_string(),
                                        serde_json::json!(doc_result.document_id),
                                    );
                                    obj.insert(
                                        "source_record_id".to_string(),
                                        serde_json::json!(doc_result.id),
                                    );
                                }
                                all_covenants.push(covenant_with_context);
                            }
                        }
                    } else {
                        // No filter, include all covenants
                        let mut covenant_with_context = covenant.clone();
                        if let Some(obj) = covenant_with_context.as_object_mut() {
                            obj.insert(
                                "source_document_id".to_string(),
                                serde_json::json!(doc_result.document_id),
                            );
                            obj.insert(
                                "source_record_id".to_string(),
                                serde_json::json!(doc_result.id),
                            );
                        }
                        all_covenants.push(covenant_with_context);
                    }
                }
            }
        }

        info!("Retrieved {} covenants from SurrealDB", all_covenants.len());
        Ok(all_covenants)
    }

    /// Query covenants with advanced filtering and pagination
    ///
    /// This method extends the basic covenant query with additional filters and pagination support.
    /// It uses the existing `query_covenants()` method as a base and applies additional filters in-memory.
    ///
    /// # Arguments
    /// * `query` - CovenantQuery struct with all filter parameters
    ///
    /// # Returns
    /// Tuple of (filtered covenant Vec, total count before pagination)
    #[allow(dead_code)]
    pub async fn query_covenants_filtered(
        &self,
        query: &crate::models::covenant_query::CovenantQuery,
    ) -> Result<(Vec<Value>, usize), AppError> {
        info!("Querying covenants with filters: {:?}", query);

        // Step 1: Use existing query_covenants for document_id and covenant_type filtering
        let base_covenants = self
            .query_covenants(query.document_id.as_deref(), query.covenant_type.as_deref())
            .await?;

        // Step 2: Apply additional in-memory filters
        let mut filtered = base_covenants;

        // Filter by subtype (case-insensitive exact match)
        if let Some(subtype_filter) = &query.subtype {
            let subtype_lower = subtype_filter.to_lowercase();
            filtered.retain(|covenant| {
                if let Some(subtype) = covenant.get("subtype").and_then(|v| v.as_str()) {
                    subtype.to_lowercase() == subtype_lower
                } else {
                    false
                }
            });
        }

        // Filter by test_frequency (case-insensitive exact match)
        if let Some(frequency_filter) = &query.test_frequency {
            let frequency_lower = frequency_filter.to_lowercase();
            filtered.retain(|covenant| {
                if let Some(frequency) = covenant.get("test_frequency").and_then(|v| v.as_str()) {
                    frequency.to_lowercase() == frequency_lower
                } else {
                    false
                }
            });
        }

        // Full-text search (case-insensitive substring match in definition, subtype, requirements)
        if let Some(search_term) = &query.search {
            let search_lower = search_term.to_lowercase();
            filtered.retain(|covenant| {
                // Search in definition
                if let Some(definition) = covenant.get("definition").and_then(|v| v.as_str()) {
                    if definition.to_lowercase().contains(&search_lower) {
                        return true;
                    }
                }

                // Search in subtype
                if let Some(subtype) = covenant.get("subtype").and_then(|v| v.as_str()) {
                    if subtype.to_lowercase().contains(&search_lower) {
                        return true;
                    }
                }

                // Search in requirements (serialize JSON to string)
                if let Some(requirements) = covenant.get("requirements") {
                    let req_str = requirements.to_string().to_lowercase();
                    if req_str.contains(&search_lower) {
                        return true;
                    }
                }

                false
            });
        }

        // Step 3: Calculate total count before pagination
        let total_count = filtered.len();

        // Step 4: Apply pagination
        let paginated = filtered
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .collect::<Vec<_>>();

        info!(
            "Retrieved {} covenants (total: {}) with filters: document_id={:?}, type={:?}, subtype={:?}, frequency={:?}, search={:?}",
            paginated.len(),
            total_count,
            query.document_id,
            query.covenant_type,
            query.subtype,
            query.test_frequency,
            query.search
        );

        Ok((paginated, total_count))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[tokio::test]
    #[ignore] // Requires SurrealDB running
    async fn test_store_and_retrieve() {
        let config = SurrealDbConfig {
            url: "ws://localhost:8000".to_string(),
            namespace: "test".to_string(),
            database: "test_taxonomy".to_string(),
            username: Some("root".to_string()),
            password: Some("root".to_string()),
        };

        let service = SurrealDbTaxonomyService::new(config).await.unwrap();

        let test_json = json!({
            "document_type": "credit_agreement",
            "document_id": "CA-TEST-001",
            "executed_pdf_hash": "sha256:test123",
            "borrower_legal_name": "Test Corp",
            "effective_date": "2025-01-01"
        });

        let id = service.store_taxonomy_json(&test_json, None).await.unwrap();

        let retrieved = service.get_taxonomy_document(&id).await.unwrap();
        assert!(retrieved.is_some());

        let doc = retrieved.unwrap();
        assert_eq!(doc.document_type, "credit_agreement");
        assert_eq!(doc.document_id, "CA-TEST-001");
    }
}
