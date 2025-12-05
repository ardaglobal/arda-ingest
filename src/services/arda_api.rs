#![allow(dead_code)]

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

    /// Create a single loan tape record
    ///
    /// Creates a new deal with comprehensive loan tape fields including
    /// collateral information, credit metrics, and blockchain tracking.
    pub async fn create_loan_tape(
        &self,
        request: CreateLoanTapeRequest,
    ) -> Result<LoanTapeResponse, AppError> {
        info!("Creating loan tape record");

        let url = self.build_loan_tape_url("");
        let response = self
            .request_builder(reqwest::Method::POST, &url)
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_loan_tape_response(response).await
    }

    /// Create multiple loan tape records in bulk
    ///
    /// Creates multiple deal records with comprehensive loan tape fields.
    /// All records are created in a single transaction for atomicity.
    pub async fn create_bulk_loan_tape(
        &self,
        request: BulkCreateLoanTapeRequest,
    ) -> Result<BulkLoanTapeResponse, AppError> {
        info!("Creating {} loan tape records in bulk for document {}", request.records.len(), request.document_id);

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
                let bulk_response = response
                    .json::<BulkLoanTapeResponse>()
                    .await
                    .map_err(|e| {
                        AppError::ExternalApiError(format!(
                            "Failed to parse bulk response: {}",
                            e
                        ))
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

    /// Get a single loan tape record by ID
    ///
    /// Retrieves a complete loan tape record with all joined and computed fields.
    pub async fn get_loan_tape(
        &self,
        loan_id: &uuid::Uuid,
    ) -> Result<LoanTapeResponse, AppError> {
        info!("Fetching loan tape record: {}", loan_id);

        let url = self.build_loan_tape_url(&format!("/{}", loan_id));
        let response = self
            .request_builder(reqwest::Method::GET, &url)
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        self.handle_loan_tape_response(response).await
    }

    /// List loan tape records with pagination and filtering
    ///
    /// Retrieves loan tape records with full detail including:
    /// - Company information (originator/investor names and KYB status)
    /// - Computed metrics (APR, days to maturity)
    /// - Payment statistics (aggregated from deal_payments table)
    pub async fn list_loan_tapes(
        &self,
        query: ListLoanTapeQuery,
    ) -> Result<LoanTapeListResponse, AppError> {
        info!("Listing loan tape records");

        let url = self.build_loan_tape_url("");

        let mut request = self.request_builder(reqwest::Method::GET, &url);

        // Add query parameters if present
        if let Some(status) = &query.status {
            request = request.query(&[("status", status)]);
        }
        if let Some(limit) = query.limit {
            request = request.query(&[("limit", limit.to_string())]);
        }
        if let Some(offset) = query.offset {
            request = request.query(&[("offset", offset.to_string())]);
        }

        let response = request
            .send()
            .await
            .map_err(|e| AppError::ExternalApiError(format!("Failed to send request: {}", e)))?;

        let status = response.status();

        match status {
            StatusCode::OK => {
                debug!("Successfully listed loan tape records");
                let list_response = response
                    .json::<LoanTapeListResponse>()
                    .await
                    .map_err(|e| {
                        AppError::ExternalApiError(format!(
                            "Failed to parse list response: {}",
                            e
                        ))
                    })?;
                Ok(list_response)
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Bad request for list loan tapes: {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid list request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                error!("Unauthorized request for list loan tapes");
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API key configuration".to_string(),
                ))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Server error for list loan tapes: {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Server error: {}",
                    error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!(
                    "Unexpected status {} for list loan tapes: {}",
                    status, error_text
                );
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }

    /// Handle loan tape API response
    async fn handle_loan_tape_response(
        &self,
        response: reqwest::Response,
    ) -> Result<LoanTapeResponse, AppError> {
        let status = response.status();

        match status {
            StatusCode::OK | StatusCode::CREATED => {
                debug!("Successfully processed loan tape request");
                let loan_tape_response = response
                    .json::<LoanTapeResponse>()
                    .await
                    .map_err(|e| {
                        AppError::ExternalApiError(format!(
                            "Failed to parse loan tape response: {}",
                            e
                        ))
                    })?;
                Ok(loan_tape_response)
            }
            StatusCode::BAD_REQUEST => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Bad request for loan tape: {}", error_text);
                Err(AppError::ValidationError(format!(
                    "Invalid loan tape request: {}",
                    error_text
                )))
            }
            StatusCode::UNAUTHORIZED => {
                error!("Unauthorized request for loan tape");
                Err(AppError::ExternalApiError(
                    "Unauthorized: Check API key configuration".to_string(),
                ))
            }
            StatusCode::NOT_FOUND => {
                error!("Loan tape record not found");
                Err(AppError::NotFound("Loan tape record not found".to_string()))
            }
            StatusCode::INTERNAL_SERVER_ERROR => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Server error for loan tape: {}", error_text);
                Err(AppError::ExternalApiError(format!(
                    "Server error: {}",
                    error_text
                )))
            }
            _ => {
                let error_text = response.text().await.unwrap_or_default();
                error!("Unexpected status {} for loan tape: {}", status, error_text);
                Err(AppError::ExternalApiError(format!(
                    "Unexpected response status {}: {}",
                    status, error_text
                )))
            }
        }
    }
}
