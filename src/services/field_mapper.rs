use crate::{
    config::{NuExtractConfig, SurrealDbConfig},
    error::AppError,
    models::{document::DocumentType, field_mapping::*},
    services::extract::ExtractClient,
};
use chrono::Utc;
use serde_json::json;
use std::collections::HashMap;
use surrealdb::{engine::any::Any, Surreal};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Service for intelligent field mapping between CSV columns and ARDA taxonomy
#[derive(Clone)]
pub struct FieldMapperService {
    db: Surreal<Any>,
    extract_service: ExtractClient,
    nuextract_config: NuExtractConfig,
}

impl FieldMapperService {
    /// Create a new field mapper service
    pub async fn new(
        db_config: SurrealDbConfig,
        extract_service: ExtractClient,
        nuextract_config: NuExtractConfig,
    ) -> Result<Self, AppError> {
        info!("Initializing FieldMapperService");

        // Connect to SurrealDB
        let db = surrealdb::engine::any::connect(&db_config.url)
            .await
            .map_err(|e| {
                error!("Failed to connect to SurrealDB: {}", e);
                AppError::InternalError(format!("SurrealDB connection failed: {}", e))
            })?;

        db.use_ns(&db_config.namespace)
            .use_db(&db_config.database)
            .await
            .map_err(|e| {
                error!("Failed to use namespace/database: {}", e);
                AppError::InternalError(format!("SurrealDB namespace/database error: {}", e))
            })?;

        Ok(Self {
            db,
            extract_service,
            nuextract_config,
        })
    }

    /// Get taxonomy schema for loan tape fields
    pub fn get_taxonomy_schema() -> Vec<TaxonomyField> {
        vec![
            TaxonomyField {
                name: "loan_id".to_string(),
                description: "Unique loan identifier".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["L12345".to_string(), "LOAN-001".to_string()],
            },
            TaxonomyField {
                name: "originator_id".to_string(),
                description: "UUID of the originating company".to_string(),
                data_type: "UUID".to_string(),
                required: true,
                examples: vec!["550e8400-e29b-41d4-a716-446655440000".to_string()],
            },
            TaxonomyField {
                name: "principal_amount".to_string(),
                description: "Original loan principal amount in USD".to_string(),
                data_type: "Decimal".to_string(),
                required: true,
                examples: vec!["100000.00".to_string(), "250000".to_string()],
            },
            TaxonomyField {
                name: "outstanding_balance".to_string(),
                description: "Current outstanding loan balance in USD".to_string(),
                data_type: "Decimal".to_string(),
                required: true,
                examples: vec!["95000.00".to_string(), "240000".to_string()],
            },
            TaxonomyField {
                name: "interest_rate_bps".to_string(),
                description: "Interest rate in basis points (e.g., 875 = 8.75%)".to_string(),
                data_type: "Integer".to_string(),
                required: true,
                examples: vec!["875".to_string(), "1250".to_string()],
            },
            TaxonomyField {
                name: "deal_status".to_string(),
                description: "Current status: originated, active, paid_off, closed, defaulted"
                    .to_string(),
                data_type: "String".to_string(),
                required: true,
                examples: vec!["active".to_string(), "paid_off".to_string()],
            },
            TaxonomyField {
                name: "originated_at".to_string(),
                description: "Loan origination date".to_string(),
                data_type: "DateTime".to_string(),
                required: true,
                examples: vec!["2024-01-15".to_string(), "01/15/2024".to_string()],
            },
            TaxonomyField {
                name: "custom_deal_id".to_string(),
                description: "Custom deal identifier from originator's system".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["DEAL-2024-001".to_string()],
            },
            TaxonomyField {
                name: "title".to_string(),
                description: "Deal or loan title".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["Commercial Real Estate Loan".to_string()],
            },
            TaxonomyField {
                name: "description".to_string(),
                description: "Detailed description of the loan".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["Bridge loan for office building".to_string()],
            },
            TaxonomyField {
                name: "investor_id".to_string(),
                description: "UUID of the investing company".to_string(),
                data_type: "UUID".to_string(),
                required: false,
                examples: vec!["660e8400-e29b-41d4-a716-446655440001".to_string()],
            },
            TaxonomyField {
                name: "asset_class".to_string(),
                description: "Asset class of the loan".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["Real Estate".to_string(), "Equipment".to_string()],
            },
            TaxonomyField {
                name: "industry".to_string(),
                description: "Industry sector of the borrower".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["Healthcare".to_string(), "Technology".to_string()],
            },
            TaxonomyField {
                name: "region".to_string(),
                description: "Geographic region".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["Northeast".to_string(), "California".to_string()],
            },
            TaxonomyField {
                name: "risk_level".to_string(),
                description: "Risk assessment: low, medium, high".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["low".to_string(), "medium".to_string(), "high".to_string()],
            },
            TaxonomyField {
                name: "maturity_date".to_string(),
                description: "Loan maturity date".to_string(),
                data_type: "DateTime".to_string(),
                required: false,
                examples: vec!["2029-01-15".to_string(), "01/15/2029".to_string()],
            },
            TaxonomyField {
                name: "payment_frequency".to_string(),
                description: "Payment frequency: daily, weekly, monthly, quarterly, etc."
                    .to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["monthly".to_string(), "quarterly".to_string()],
            },
            TaxonomyField {
                name: "collateral_type".to_string(),
                description: "Type of collateral securing the loan".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["Real Estate".to_string(), "Equipment".to_string()],
            },
            TaxonomyField {
                name: "collateral_value".to_string(),
                description: "Value of collateral in USD".to_string(),
                data_type: "Decimal".to_string(),
                required: false,
                examples: vec!["150000.00".to_string()],
            },
            TaxonomyField {
                name: "ltv_ratio".to_string(),
                description: "Loan-to-Value ratio (0-1 range, e.g., 0.7143 = 71.43%)".to_string(),
                data_type: "Decimal".to_string(),
                required: false,
                examples: vec!["0.7143".to_string(), "71.43".to_string()],
            },
            TaxonomyField {
                name: "dscr".to_string(),
                description: "Debt Service Coverage Ratio".to_string(),
                data_type: "Decimal".to_string(),
                required: false,
                examples: vec!["1.25".to_string(), "1.5".to_string()],
            },
            TaxonomyField {
                name: "credit_score".to_string(),
                description: "Borrower's credit score (300-850)".to_string(),
                data_type: "Integer".to_string(),
                required: false,
                examples: vec!["720".to_string(), "680".to_string()],
            },
            TaxonomyField {
                name: "proof_included".to_string(),
                description: "Whether this deal is included in a ZK proof batch".to_string(),
                data_type: "Boolean".to_string(),
                required: false,
                examples: vec!["true".to_string(), "false".to_string()],
            },
            TaxonomyField {
                name: "state_transition_hash".to_string(),
                description: "Blockchain transaction hash for state transitions".to_string(),
                data_type: "String".to_string(),
                required: false,
                examples: vec!["0x1234abcd...".to_string()],
            },
        ]
    }

    /// Normalize field name for matching (lowercase, no spaces/underscores)
    fn normalize_field_name(name: &str) -> String {
        name.to_lowercase()
            .replace(" ", "")
            .replace("_", "")
            .replace("-", "")
    }

    /// Check cache for existing mapping
    pub async fn get_cached_mapping(
        &self,
        source_field: &str,
    ) -> Result<Option<CachedFieldMapping>, AppError> {
        let normalized = Self::normalize_field_name(source_field);

        debug!(
            "Checking cache for field: {} (normalized: {})",
            source_field, normalized
        );

        // Query by normalized source_field
        let mut result = self.db
            .query("SELECT * FROM field_mappings WHERE string::lowercase(string::replace(string::replace(source_field, ' ', ''), '_', '')) = $normalized AND approved_by_user = true LIMIT 1")
            .bind(("normalized", normalized.clone()))
            .await
            .map_err(|e| {
                error!("Failed to query cached mappings: {}", e);
                AppError::InternalError(format!("Cache query failed: {}", e))
            })?;

        let mappings: Vec<CachedFieldMapping> = result.take(0).map_err(|e| {
            error!("Failed to deserialize cached mapping: {}", e);
            AppError::InternalError(format!("Cache deserialization failed: {}", e))
        })?;

        if let Some(mut mapping) = mappings.into_iter().next() {
            info!(
                "Found cached mapping: {} -> {}",
                source_field, mapping.target_field
            );

            // Update last_used_at and usage_count
            let now = Utc::now();
            let new_usage_count = mapping.usage_count + 1;

            self.db
                .query("UPDATE $id SET last_used_at = $now, usage_count = $count")
                .bind(("id", mapping.id.clone().unwrap()))
                .bind(("now", now))
                .bind(("count", new_usage_count))
                .await
                .map_err(|e| {
                    warn!("Failed to update mapping usage stats: {}", e);
                    AppError::InternalError(format!("Cache update failed: {}", e))
                })?;

            mapping.last_used_at = Some(now);
            mapping.usage_count = new_usage_count;

            Ok(Some(mapping))
        } else {
            debug!("No cached mapping found for: {}", source_field);
            Ok(None)
        }
    }

    /// Generate AI-powered mapping suggestions for unrecognized fields
    pub async fn generate_suggestions(
        &self,
        csv_headers: &[String],
        sample_rows: &[HashMap<String, String>],
    ) -> Result<Vec<FieldMappingSuggestion>, AppError> {
        info!(
            "Generating AI mapping suggestions for {} fields",
            csv_headers.len()
        );

        let taxonomy = Self::get_taxonomy_schema();
        let mut suggestions = Vec::new();

        // Build context for the AI
        let mut field_contexts = Vec::new();
        for header in csv_headers {
            let mut sample_values = Vec::new();
            for row in sample_rows.iter().take(5) {
                if let Some(value) = row.get(header) {
                    if !value.is_empty() {
                        sample_values.push(value.clone());
                    }
                }
            }

            field_contexts.push(json!({
                "csv_column": header,
                "sample_values": sample_values,
            }));
        }

        // Build taxonomy reference
        let taxonomy_json: Vec<_> = taxonomy
            .iter()
            .map(|f| {
                json!({
                    "name": f.name,
                    "description": f.description,
                    "data_type": f.data_type,
                    "required": f.required,
                    "examples": f.examples,
                })
            })
            .collect();

        // Create the extraction schema for Modal NuExtract
        let schema = json!({
            "field_mappings": {
                "type": "array",
                "description": "Mappings from CSV columns to standard loan tape fields",
                "items": {
                    "type": "object",
                    "properties": {
                        "csv_column": {
                            "type": "string",
                            "description": "The original CSV column name"
                        },
                        "standard_field": {
                            "type": "string",
                            "description": "The standard field name from the taxonomy"
                        },
                        "confidence": {
                            "type": "number",
                            "description": "Confidence score from 0.0 to 1.0"
                        },
                        "explanation": {
                            "type": "string",
                            "description": "Brief explanation for this mapping"
                        }
                    },
                    "required": ["csv_column", "standard_field", "confidence", "explanation"]
                }
            }
        });

        // Build the prompt
        let prompt = format!(
            r#"You are a field mapping assistant. Your task is to map CSV column names to a standard loan tape taxonomy.

STANDARD TAXONOMY:
{}

CSV FIELDS TO MAP:
{}

Instructions:
1. For each CSV field, determine which standard taxonomy field it most likely represents
2. Consider the column name AND the sample values
3. Provide a confidence score (0.0-1.0):
   - 0.9-1.0: Very confident (exact or near-exact match)
   - 0.7-0.89: Confident (clear semantic match)
   - 0.5-0.69: Moderate (reasonable guess)
   - 0.0-0.49: Low confidence (uncertain)
4. Always provide a best guess even if confidence is low
5. Provide a brief explanation for your mapping decision

Examples of expected mappings:
- "L_ID" -> "loan_id" (high confidence)
- "credit_g" -> "credit_score" (moderate-high confidence)
- "Principal Amt" -> "principal_amount" (high confidence)
- "Orig Date" -> "originated_at" (high confidence)

Return the mappings in JSON format matching the schema."#,
            serde_json::to_string_pretty(&taxonomy_json).unwrap(),
            serde_json::to_string_pretty(&field_contexts).unwrap()
        );

        // Call Modal NuExtract
        debug!("Calling Modal NuExtract for field mapping");
        // Use generic project for field mapping
        let project_id = self.nuextract_config.project_ids.get_project_id(DocumentType::Generic);
        // Call simplified extract API (schema is pre-configured in NuExtract project)
        let extraction_result = self
            .extract_service
            .extract(&prompt, project_id)
            .await?;

        // Parse the results from extraction JSON
        if let Some(field_mappings) = extraction_result
            .extraction
            .get("field_mappings")
            .and_then(|v| v.as_array())
        {
            for mapping in field_mappings {
                let csv_column = mapping
                    .get("csv_column")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let standard_field = mapping
                    .get("standard_field")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                let confidence = mapping
                    .get("confidence")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.5) as f32;

                let explanation = mapping
                    .get("explanation")
                    .and_then(|v| v.as_str())
                    .unwrap_or("AI-generated mapping")
                    .to_string();

                // Get sample values for this column
                let mut sample_values = Vec::new();
                for row in sample_rows.iter().take(3) {
                    if let Some(value) = row.get(&csv_column) {
                        if !value.is_empty() {
                            sample_values.push(value.clone());
                        }
                    }
                }

                suggestions.push(FieldMappingSuggestion {
                    source_field: csv_column,
                    target_field: standard_field,
                    confidence,
                    explanation,
                    sample_values,
                    from_cache: false,
                });
            }
        }

        info!("Generated {} AI mapping suggestions", suggestions.len());
        Ok(suggestions)
    }

    /// Save an approved mapping to cache
    pub async fn save_mapping(
        &self,
        decision: &MappingDecision,
        sample_values: Vec<String>,
    ) -> Result<(), AppError> {
        if !decision.approved {
            // Store rejection for training data
            return self.save_rejection(decision).await;
        }

        info!(
            "Saving approved mapping: {} -> {}",
            decision.source_field, decision.target_field
        );

        let now = Utc::now();
        let id = Uuid::new_v4().to_string();

        let record = json!({
            "source_field": decision.source_field,
            "target_field": decision.target_field,
            "confidence_score": decision.confidence,
            "approved_by_user": true,
            "rejection_reason": null,
            "sample_values": sample_values,
            "created_at": now.to_rfc3339(),
            "last_used_at": now.to_rfc3339(),
            "usage_count": 1,
        });

        self.db
            .query("CREATE type::thing('field_mappings', $id) CONTENT $data")
            .bind(("id", id.clone()))
            .bind(("data", record))
            .await
            .map_err(|e| {
                error!("Failed to save mapping: {}", e);
                AppError::InternalError(format!("Failed to save mapping: {}", e))
            })?;

        Ok(())
    }

    /// Save a rejected mapping for training data
    async fn save_rejection(&self, decision: &MappingDecision) -> Result<(), AppError> {
        info!(
            "Saving rejected mapping: {} (reason: {:?})",
            decision.source_field, decision.rejection_reason
        );

        let now = Utc::now();
        let id = Uuid::new_v4().to_string();

        let record = json!({
            "source_field": decision.source_field,
            "target_field": decision.target_field,
            "confidence_score": decision.confidence,
            "approved_by_user": false,
            "rejection_reason": decision.rejection_reason,
            "sample_values": [],
            "created_at": now.to_rfc3339(),
            "last_used_at": null,
            "usage_count": 0,
        });

        self.db
            .query("CREATE type::thing('field_mappings', $id) CONTENT $data")
            .bind(("id", id.clone()))
            .bind(("data", record))
            .await
            .map_err(|e| {
                error!("Failed to save rejection: {}", e);
                AppError::InternalError(format!("Failed to save rejection: {}", e))
            })?;

        Ok(())
    }

    /// Get all cached mappings (for listing/management)
    pub async fn list_mappings(
        &self,
        query: FieldMappingsQuery,
    ) -> Result<FieldMappingsListResponse, AppError> {
        info!("Listing cached field mappings");

        let mut sql = "SELECT * FROM field_mappings WHERE 1=1".to_string();

        if let Some(true) = query.approved_only {
            sql.push_str(" AND approved_by_user = true");
        }

        if let Some(min_conf) = query.min_confidence {
            sql.push_str(&format!(" AND confidence_score >= {}", min_conf));
        }

        if let Some(min_usage) = query.min_usage {
            sql.push_str(&format!(" AND usage_count >= {}", min_usage));
        }

        sql.push_str(" ORDER BY usage_count DESC");

        if let Some(limit) = query.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }

        let mut result = self.db.query(&sql).await.map_err(|e| {
            error!("Failed to list mappings: {}", e);
            AppError::InternalError(format!("Failed to list mappings: {}", e))
        })?;

        let mappings: Vec<CachedFieldMapping> = result.take(0).map_err(|e| {
            error!("Failed to deserialize mappings: {}", e);
            AppError::InternalError(format!("Failed to deserialize mappings: {}", e))
        })?;

        let total = mappings.len();

        Ok(FieldMappingsListResponse { mappings, total })
    }

    /// Export approved mappings in OpenPipe training format
    pub async fn export_for_training(&self) -> Result<Vec<OpenPipeTrainingExample>, AppError> {
        info!("Exporting mappings for OpenPipe training");

        let mut result = self
            .db
            .query("SELECT * FROM field_mappings WHERE approved_by_user = true")
            .await
            .map_err(|e| {
                error!("Failed to query mappings: {}", e);
                AppError::InternalError(format!("Query failed: {}", e))
            })?;

        let mappings: Vec<CachedFieldMapping> = result.take(0).map_err(|e| {
            error!("Failed to deserialize mappings: {}", e);
            AppError::InternalError(format!("Deserialization failed: {}", e))
        })?;

        let examples: Vec<OpenPipeTrainingExample> = mappings
            .into_iter()
            .map(|m| OpenPipeTrainingExample {
                input: OpenPipeInput {
                    csv_column: m.source_field,
                    sample_values: m.sample_values,
                },
                output: OpenPipeOutput {
                    standard_field: m.target_field,
                    confidence: 1.0, // User-approved mappings have max confidence
                },
            })
            .collect();

        info!("Exported {} training examples", examples.len());
        Ok(examples)
    }
}
