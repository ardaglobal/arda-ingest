use crate::{
    config::ArdaApiConfig,
    error::AppError,
    models::{loan_tape::*, taxonomy::*},
};
use reqwest::{Client, StatusCode};
use tracing::{debug, error, info};

/// ARDA Credit Server API client for taxonomy endpoints
#[derive(Clone)]
pub struct ArdaApiClient {
    client: Client,
    config: ArdaApiConfig,
}

impl ArdaApiClient {
    /// Create a new ARDA API client
    pub fn new(config: ArdaApiConfig) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("Failed to build HTTP client");

        Self { client, config }
    }

    /// Build the full URL for a taxonomy API endpoint
    fn build_url(&self, path: &str) -> String {
        format!("{}/api/v1/taxonomy/{}", self.config.base_url, path)
    }

    /// Build the full URL for a loan tape API endpoint
    fn build_loan_tape_url(&self, path: &str) -> String {
        format!("{}/api/v1/loan-tape{}", self.config.base_url, path)
    }

    /// Build the full URL for a collateral API endpoint
    fn build_collateral_url(&self, path: &str) -> String {
        format!("{}/api/v1/collateral{}", self.config.base_url, path)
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

    /// Create a credit agreement
    pub async fn create_credit_agreement(
        &self,
        request: CreateCreditAgreementApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating credit agreement: {}", request.document_id);

        let url = self.build_url("credit-agreements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "credit agreement").await
    }

    /// Create a fee letter
    pub async fn create_fee_letter(
        &self,
        request: CreateFeeLetterApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating fee letter: {}", request.document_id);

        let url = self.build_url("fee-letters");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "fee letter").await
    }

    /// Create a guaranty
    pub async fn create_guaranty(
        &self,
        request: CreateGuarantyApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating guaranty: {}", request.document_id);

        let url = self.build_url("guaranties");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "guaranty").await
    }

    /// Create a security agreement
    pub async fn create_security_agreement(
        &self,
        request: CreateSecurityAgreementApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating security agreement: {}", request.document_id);

        let url = self.build_url("security-agreements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "security agreement").await
    }

    /// Create an account control agreement
    pub async fn create_account_control_agreement(
        &self,
        request: CreateAccountControlAgreementApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!(
            "Creating account control agreement: {}",
            request.document_id
        );

        let url = self.build_url("account-control-agreements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "account control agreement")
            .await
    }

    /// Create a legal opinion
    pub async fn create_legal_opinion(
        &self,
        request: CreateLegalOpinionApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating legal opinion: {}", request.document_id);

        let url = self.build_url("legal-opinions");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "legal opinion").await
    }

    /// Create a UCC financing statement
    pub async fn create_ucc_financing_statement(
        &self,
        request: CreateUccFinancingStatementApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating UCC financing statement: {}", request.document_id);

        let url = self.build_url("ucc-financing-statements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "UCC financing statement")
            .await
    }

    /// Create an assignment & assumption agreement
    pub async fn create_assignment_assumption_agreement(
        &self,
        request: CreateAssignmentAssumptionAgreementApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!(
            "Creating assignment & assumption agreement: {}",
            request.document_id
        );

        let url = self.build_url("assignment-assumption-agreements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "assignment & assumption agreement")
            .await
    }

    /// Create a participation agreement
    pub async fn create_participation_agreement(
        &self,
        request: CreateParticipationAgreementApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating participation agreement: {}", request.document_id);

        let url = self.build_url("participation-agreements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "participation agreement")
            .await
    }

    /// Create an SSI record
    pub async fn create_ssi_record(
        &self,
        request: CreateSsiRecordApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating SSI record: {}", request.document_id);

        let url = self.build_url("ssi-records");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "SSI record").await
    }

    /// Create a secondary trade
    pub async fn create_secondary_trade(
        &self,
        request: CreateSecondaryTradeApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating secondary trade: {}", request.document_id);

        let url = self.build_url("secondary-trades");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "secondary trade").await
    }

    /// Handle API response and parse taxonomy response
    async fn handle_response(
        &self,
        response: reqwest::Response,
        doc_type: &str,
    ) -> Result<TaxonomyResponse, AppError> {
        let status = response.status();

        match status {
            StatusCode::OK | StatusCode::CREATED => {
                debug!("Successfully created {}", doc_type);
                let taxonomy_response = response.json::<TaxonomyResponse>().await.map_err(|e| {
                    AppError::ExternalApiError(format!(
                        "Failed to parse response for {}: {}",
                        doc_type, e
                    ))
                })?;
                Ok(taxonomy_response)
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Bad request for {}: {}", doc_type, error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid request for {}: {}",
                    doc_type, error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                error!("Unauthorized request for {}", doc_type);
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API key configuration".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Server error for {}: {}", doc_type, error_text);
                Err(AppError::ExternalApiError(format!(
                    "Server error for {}: {}",
                    doc_type, error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected status {} for {}: {}",
                    status, doc_type, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Create multiple loan tape records in bulk
    ///
    /// Creates multiple deal records with comprehensive loan tape fields.
    /// All records are created in a single transaction for atomicity.
    pub async fn create_bulk_loan_tape(
        &self,
        request: BulkCreateLoanTapeRequest,
    ) -> Result<BulkLoanTapeResponse, AppError> {
        info!(
            "Creating {} loan tape records in bulk for document {}",
            request.records.len(),
            request.document_id
        );

        // Debug: Log the complete bulk request JSON
        if let Ok(json_str) = serde_json::to_string_pretty(&request) {
            debug!("Complete bulk request JSON:\n{}", json_str);
        }

        let url = self.build_loan_tape_url("/bulk");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        let status = response.status();

        match status {
            StatusCode::OK | StatusCode::CREATED => {
                debug!("Successfully created bulk loan tape records");
                let bulk_response = response.json::<BulkLoanTapeResponse>().await.map_err(|e| {
                    AppError::ExternalApiError(format!("Failed to parse bulk response: {}", e))
                })?;
                Ok(bulk_response)
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Bad request for bulk loan tape: {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid bulk request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                error!("Unauthorized request for bulk loan tape");
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API key configuration".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Server error for bulk loan tape: {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Server error: {}",
                    error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected status {} for bulk loan tape: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Create a single collateral record
    #[allow(dead_code)] // Kept for potential future use, but batch API is preferred
    pub async fn create_collateral(
        &self,
        request: CreateCollateralApiRequest,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Creating collateral: {}", request.name);

        let url = self.build_collateral_url("");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "collateral").await
    }

    /// Create multiple collateral records in batch
    ///
    /// Creates multiple collateral records in a single request for efficiency.
    /// Returns a batch operation response with success/error counts.
    pub async fn create_collateral_batch(
        &self,
        requests: Vec<CreateCollateralApiRequest>,
    ) -> Result<BatchOperationResponse, AppError> {
        info!("Creating {} collateral records in batch", requests.len());

        let url = self.build_collateral_url("/batch");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&requests)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        let status = response.status();

        match status {
            StatusCode::OK | StatusCode::CREATED => {
                debug!("Successfully created collateral batch");
                let batch_response =
                    response
                        .json::<BatchOperationResponse>()
                        .await
                        .map_err(|e| {
                            AppError::ExternalApiError(format!(
                                "Failed to parse batch response: {}",
                                e
                            ))
                        })?;
                Ok(batch_response)
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Bad request for collateral batch: {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid batch request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                error!("Unauthorized request for collateral batch");
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API key configuration".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Server error for collateral batch: {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Server error: {}",
                    error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected status {} for collateral batch: {}",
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
