use crate::{config::ArdaApiConfig, error::AppError};
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use surrealdb::{engine::any::Any, Surreal};
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Company registration request matching ARDA API schema
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct CompanyRegistrationRequest {
    pub company_name: String,
    pub company_type: String,
    pub business_email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business_phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub industry: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jurisdiction: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration_number: Option<String>,
}

/// Company response from ARDA API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyResponse {
    pub id: Uuid,
    pub company_name: String,
    pub company_type: String,
    pub business_email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business_phone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub industry: Option<String>,
    pub kyb_status: String,
}

/// Cached company mapping stored in SurrealDB
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyCache {
    /// Normalized company name (lowercase, trimmed)
    pub name_key: String,

    /// Original company name
    pub company_name: String,

    /// Company UUID from ARDA API
    pub company_id: Uuid,

    /// Company type (originator, investor, servicer, etc.)
    pub company_type: String,

    /// When this cache entry was created
    pub cached_at: chrono::DateTime<chrono::Utc>,

    /// Number of times this mapping has been used
    pub usage_count: i64,
}

/// Service for managing companies via ARDA API with local caching
#[derive(Clone)]
pub struct CompanyService {
    client: Client,
    config: ArdaApiConfig,
    db: Surreal<Any>,
}

impl CompanyService {
    /// Create a new company service
    pub fn new(config: ArdaApiConfig, db: Surreal<Any>) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("Failed to build HTTP client");

        Self { client, config, db }
    }

    /// Build the full URL for a company API endpoint
    fn build_url(&self, path: &str) -> String {
        format!("{}/api/v1/companies{}", self.config.base_url, path)
    }

    /// Create a request builder with authentication headers
    fn request_builder(&self, method: reqwest::Method, url: &str) -> reqwest::RequestBuilder {
        let mut builder = self.client.request(method, url);

        // Add API key if configured
        if let Some(api_key) = &self.config.api_key {
            builder = builder.header("Authorization", format!("Bearer {}", api_key));
        }

        builder.header("Content-Type", "application/json")
    }

    /// Normalize company name for cache lookup (lowercase, trimmed)
    #[allow(dead_code)]
    fn normalize_name(name: &str) -> String {
        name.trim().to_lowercase()
    }

    /// Look up a company by name, returning cached UUID if available
    ///
    /// This checks the local SurrealDB cache first for faster lookups.
    /// If not found in cache, returns None (caller should create the company).
    #[allow(dead_code)]
    pub async fn lookup_company(&self, company_name: &str) -> Result<Option<Uuid>, AppError> {
        let name_key = Self::normalize_name(company_name);

        debug!("Looking up company in cache: {}", company_name);

        // Query cache from SurrealDB
        let query = "SELECT * FROM company_cache WHERE name_key = $name_key LIMIT 1";
        let mut result = self
            .db
            .query(query)
            .bind(("name_key", name_key.clone()))
            .await
            .map_err(|e| AppError::InternalError(format!("Cache lookup failed: {}", e)))?;

        let cached: Option<CompanyCache> = result
            .take(0)
            .map_err(|e| AppError::InternalError(format!("Failed to parse cache result: {}", e)))?;

        if let Some(cached) = cached {
            info!(
                "Found company in cache: {} -> {}",
                company_name, cached.company_id
            );

            // Increment usage count
            let _ = self.increment_usage_count(&name_key).await;

            Ok(Some(cached.company_id))
        } else {
            debug!("Company not found in cache: {}", company_name);
            Ok(None)
        }
    }

    /// Increment the usage count for a cached company
    #[allow(dead_code)]
    async fn increment_usage_count(&self, name_key: &str) -> Result<(), AppError> {
        let name_key_owned = name_key.to_string();
        let query = "UPDATE company_cache SET usage_count += 1 WHERE name_key = $name_key";
        self.db
            .query(query)
            .bind(("name_key", name_key_owned))
            .await
            .map_err(|e| {
                warn!("Failed to increment usage count: {}", e);
                AppError::InternalError(format!("Failed to increment usage count: {}", e))
            })?;

        Ok(())
    }

    /// Register a new company with ARDA API and cache the result
    ///
    /// This creates the company in the ARDA system and stores the mapping
    /// in local cache for future lookups.
    #[allow(dead_code)]
    pub async fn register_company(
        &self,
        company_name: String,
        company_type: String,
        industry: Option<String>,
    ) -> Result<Uuid, AppError> {
        info!(
            "Registering new company: {} (type: {})",
            company_name, company_type
        );

        // Generate a placeholder email for auto-created companies
        // In production, you might want to use a real email validation service
        let business_email = format!(
            "{}@placeholder.arda.global",
            Self::normalize_name(&company_name).replace(" ", ".")
        );

        let request = CompanyRegistrationRequest {
            company_name: company_name.clone(),
            company_type: company_type.clone(),
            business_email,
            business_phone: None,
            description: Some("Auto-created during document ingestion".to_string()),
            industry,
            jurisdiction: None,
            registration_number: None,
        };

        let url = self.build_url("/register");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        let status = response.status();

        match status {
            StatusCode::OK | StatusCode::CREATED => {
                let company_response = response.json::<CompanyResponse>().await.map_err(|e| {
                    AppError::ExternalApiError(format!("Failed to parse response: {}", e))
                })?;

                info!(
                    "Successfully registered company: {} -> {}",
                    company_name, company_response.id
                );

                // Cache the result
                self.cache_company(&company_name, company_response.id, &company_type)
                    .await?;

                Ok(company_response.id)
            }
            StatusCode::CONFLICT => {
                // Company already exists - try to extract ID from error message
                // or perform a search
                warn!("Company already exists: {}", company_name);

                // Return a helpful error that caller can handle
                Err(AppError::ValidationError(format!(
                    "Company '{}' already exists. Please use lookup first.",
                    company_name
                )))
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Bad request for company registration: {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid company registration: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                error!("Unauthorized company registration request");
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API key configuration".to_string(),
                ))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected status {} for company registration: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Cache a company name-to-UUID mapping in SurrealDB
    #[allow(dead_code)]
    async fn cache_company(
        &self,
        company_name: &str,
        company_id: Uuid,
        company_type: &str,
    ) -> Result<(), AppError> {
        let name_key = Self::normalize_name(company_name);

        let cache_entry = CompanyCache {
            name_key: name_key.clone(),
            company_name: company_name.to_string(),
            company_id,
            company_type: company_type.to_string(),
            cached_at: chrono::Utc::now(),
            usage_count: 0,
        };

        // Use UPSERT to handle duplicates gracefully
        let _: Option<CompanyCache> = self
            .db
            .update(("company_cache", name_key))
            .content(cache_entry)
            .await
            .map_err(|e| AppError::InternalError(format!("Failed to cache company: {}", e)))?;

        debug!("Cached company mapping: {} -> {}", company_name, company_id);
        Ok(())
    }

    /// Get or create a company, returning its UUID
    ///
    /// This is the main entry point for resolving company names to UUIDs.
    /// It will:
    /// 1. Check the local cache
    /// 2. If not found, register the company with ARDA API
    /// 3. Cache the result
    /// 4. Return the UUID
    #[allow(dead_code)]
    pub async fn get_or_create_company(
        &self,
        company_name: &str,
        company_type: &str,
        industry: Option<String>,
    ) -> Result<Uuid, AppError> {
        // Try cache first
        if let Some(company_id) = self.lookup_company(company_name).await? {
            return Ok(company_id);
        }

        // Not in cache, register new company
        info!("Company not in cache, registering: {}", company_name);
        self.register_company(company_name.to_string(), company_type.to_string(), industry)
            .await
    }

    /// Get company details by UUID from ARDA API
    #[allow(dead_code)]
    pub async fn get_company(&self, company_id: Uuid) -> Result<CompanyResponse, AppError> {
        debug!("Fetching company details: {}", company_id);

        let url = self.build_url(&format!("/{}", company_id));
        let response = self
            .request_builder(reqwest::Method::GET, &url)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        let status = response.status();

        match status {
            StatusCode::OK => {
                let company_response = response.json::<CompanyResponse>().await.map_err(|e| {
                    AppError::ExternalApiError(format!("Failed to parse response: {}", e))
                })?;
                Ok(company_response)
            }
            StatusCode::NOT_FOUND => {
                error!("Company not found: {}", company_id);
                Err(AppError::NotFound(format!(
                    "Company not found: {}",
                    company_id
                )))
            }
            StatusCode::FORBIDDEN => {
                error!("Access denied to company: {}", company_id);
                Err(AppError::ExternalApiError(
                    "Access denied to company".to_string(),
                ))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected status {} for get company: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Clear the company cache (useful for testing or cache invalidation)
    #[allow(dead_code)]
    pub async fn clear_cache(&self) -> Result<(), AppError> {
        info!("Clearing company cache");

        let _: Vec<CompanyCache> = self
            .db
            .delete("company_cache")
            .await
            .map_err(|e| AppError::InternalError(format!("Failed to clear cache: {}", e)))?;

        Ok(())
    }

    /// Export cache statistics
    #[allow(dead_code)]
    pub async fn get_cache_stats(&self) -> Result<Vec<CompanyCache>, AppError> {
        debug!("Fetching cache statistics");

        let query = "SELECT * FROM company_cache ORDER BY usage_count DESC";
        let mut result =
            self.db.query(query).await.map_err(|e| {
                AppError::InternalError(format!("Failed to fetch cache stats: {}", e))
            })?;

        let stats: Vec<CompanyCache> = result
            .take(0)
            .map_err(|e| AppError::InternalError(format!("Failed to parse cache stats: {}", e)))?;

        Ok(stats)
    }
}
