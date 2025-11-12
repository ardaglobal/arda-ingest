use crate::{
    config::ArdaApiConfig,
    error::AppError,
    models::taxonomy::*,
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

    /// Build the full URL for an API endpoint
    fn build_url(&self, path: &str) -> String {
        format!("{}/api/v1/taxonomy/{}", self.config.base_url, path)
    }

    /// Create a request builder with authentication headers
    fn request_builder(
        &self,
        method: reqwest::Method,
        url: &str,
    ) -> reqwest::RequestBuilder {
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
        info!("Creating account control agreement: {}", request.document_id);

        let url = self.build_url("account-control-agreements");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_response(response, "account control agreement").await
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

        self.handle_response(response, "UCC financing statement").await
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

        self.handle_response(response, "participation agreement").await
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
                let taxonomy_response = response
                    .json::<TaxonomyResponse>()
                    .await
                    .map_err(|e| {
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
                Err(AppError::ExternalApiError(format!(
                    "Unauthorized: Check API key configuration"
                )))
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
                error!("Unexpected status {} for {}: {}", status, doc_type, error_text);
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Insert deal tape data to ARDA taxonomy (PLACEHOLDER)
    ///
    /// TODO: This is a placeholder for the future ARDA Credit Server deal tape endpoint
    /// that will be built to receive and process deal tape data.
    ///
    /// # Arguments
    /// * `document_id` - UUID of the document
    /// * `deal_tape_data` - Parsed and validated deal tape JSON
    pub async fn insert_deal_tape_taxonomy(
        &self,
        _document_id: &uuid::Uuid,
        _deal_tape_data: serde_json::Value,
    ) -> Result<(), AppError> {
        info!("TODO: Insert deal tape data to ARDA Credit Server (placeholder)");

        // TODO: Implement actual API call when endpoint is ready
        // Example:
        // let url = self.build_url("deal-tapes");
        // let response = self
        //     .request_builder(reqwest::Method::POST, &url)
        //     .json(&deal_tape_data)
        //     .send()
        //     .await?;

        Ok(())
    }
}
