#![allow(dead_code)]

use crate::{
    error::AppError,
    models::taxonomy::*,
    services::{arda_api::ArdaApiClient, surrealdb_taxonomy::SurrealDbTaxonomyService},
};
use serde_json::Value;
use tracing::{error, info, warn};

/// Service responsible for inserting taxonomy data extracted by NuExtract
/// into both the ARDA database (via Credit Server API) and SurrealDB for AI agent access
pub struct TaxonomyInsertionService {
    arda_client: ArdaApiClient,
    surrealdb_service: SurrealDbTaxonomyService,
}

impl TaxonomyInsertionService {
    /// Create a new taxonomy insertion service
    ///
    /// # Arguments
    /// * `arda_client` - Client for ARDA Credit Server API
    /// * `surrealdb_service` - Service for storing JSON in SurrealDB
    pub fn new(arda_client: ArdaApiClient, surrealdb_service: SurrealDbTaxonomyService) -> Self {
        Self {
            arda_client,
            surrealdb_service,
        }
    }

    /// Process NuExtract output and insert into both ARDA database and SurrealDB
    ///
    /// This function takes the JSON output from NuExtract (which has already been BAML validated)
    /// and performs two operations:
    /// 1. Inserts structured data into ARDA database via Credit Server API
    /// 2. Stores the complete BAML JSON in SurrealDB for AI agent access
    ///
    /// The JSON should contain a "document_type" field that indicates which taxonomy type
    /// this document belongs to.
    pub async fn process_nuextract_output(
        &self,
        nuextract_json: Value,
    ) -> Result<TaxonomyResponse, AppError> {
        info!("Processing NuExtract output for dual insertion (ARDA API + SurrealDB)");

        // Parse the taxonomy document from JSON
        let taxonomy_doc: TaxonomyDocument = serde_json::from_value(nuextract_json.clone())
            .map_err(|e| {
                error!(
                    "Failed to parse NuExtract JSON into taxonomy document: {}",
                    e
                );
                AppError::ValidationError(format!(
                    "Invalid taxonomy document structure: {}. Expected a 'document_type' field.",
                    e
                ))
            })?;

        // Step 1: Insert structured data into ARDA database via Credit Server API
        let arda_response = match taxonomy_doc {
            TaxonomyDocument::CreditAgreement(request) => {
                info!("Inserting Credit Agreement into ARDA database");
                self.arda_client.create_credit_agreement(request).await
            }
            TaxonomyDocument::FeeLetter(request) => {
                info!("Inserting Fee Letter into ARDA database");
                self.arda_client.create_fee_letter(request).await
            }
            TaxonomyDocument::Guaranty(request) => {
                info!("Inserting Guaranty into ARDA database");
                self.arda_client.create_guaranty(request).await
            }
            TaxonomyDocument::SecurityAgreement(request) => {
                info!("Inserting Security Agreement into ARDA database");
                self.arda_client.create_security_agreement(request).await
            }
            TaxonomyDocument::AccountControlAgreement(request) => {
                info!("Inserting Account Control Agreement into ARDA database");
                self.arda_client
                    .create_account_control_agreement(request)
                    .await
            }
            TaxonomyDocument::LegalOpinion(request) => {
                info!("Inserting Legal Opinion into ARDA database");
                self.arda_client.create_legal_opinion(request).await
            }
            TaxonomyDocument::UccFinancingStatement(request) => {
                info!("Inserting UCC Financing Statement into ARDA database");
                self.arda_client
                    .create_ucc_financing_statement(request)
                    .await
            }
            TaxonomyDocument::AssignmentAssumptionAgreement(request) => {
                info!("Inserting Assignment & Assumption Agreement into ARDA database");
                self.arda_client
                    .create_assignment_assumption_agreement(request)
                    .await
            }
            TaxonomyDocument::ParticipationAgreement(request) => {
                info!("Inserting Participation Agreement into ARDA database");
                self.arda_client
                    .create_participation_agreement(request)
                    .await
            }
            TaxonomyDocument::SsiRecord(request) => {
                info!("Inserting SSI Record into ARDA database");
                self.arda_client.create_ssi_record(request).await
            }
            TaxonomyDocument::SecondaryTrade(request) => {
                info!("Inserting Secondary Trade into ARDA database");
                self.arda_client.create_secondary_trade(request).await
            }
        }?;

        info!(
            "Successfully inserted into ARDA database with ID: {}",
            arda_response.id
        );

        // Step 2: Store the complete BAML JSON in SurrealDB for AI agent access
        info!("Storing BAML JSON in SurrealDB for AI agent access");
        let surrealdb_id = self
            .surrealdb_service
            .store_taxonomy_json(&nuextract_json, Some(arda_response.id.clone()))
            .await?;

        info!(
            "Successfully stored BAML JSON in SurrealDB with ID: {}",
            surrealdb_id
        );

        Ok(arda_response)
    }

    /// Process multiple NuExtract outputs (batch processing)
    ///
    /// This is useful if NuExtract returns multiple taxonomy records from a single document.
    pub async fn process_nuextract_batch(
        &self,
        nuextract_outputs: Vec<Value>,
    ) -> Result<BatchProcessingResult, AppError> {
        info!(
            "Processing batch of {} NuExtract outputs",
            nuextract_outputs.len()
        );

        let mut results = BatchProcessingResult {
            total: nuextract_outputs.len(),
            successful: 0,
            failed: 0,
            responses: Vec::new(),
            errors: Vec::new(),
        };

        for (index, output) in nuextract_outputs.into_iter().enumerate() {
            match self.process_nuextract_output(output).await {
                Ok(response) => {
                    results.successful += 1;
                    results.responses.push(response);
                }
                Err(e) => {
                    results.failed += 1;
                    warn!("Failed to process document at index {}: {}", index, e);
                    results.errors.push(BatchProcessingError {
                        index,
                        error: e.to_string(),
                    });
                }
            }
        }

        info!(
            "Batch processing completed: {} successful, {} failed",
            results.successful, results.failed
        );

        Ok(results)
    }

    /// Validate that the NuExtract JSON has the required structure
    ///
    /// This performs a basic check before attempting to insert.
    pub fn validate_nuextract_output(&self, json: &Value) -> Result<(), AppError> {
        // Check that it's an object
        if !json.is_object() {
            return Err(AppError::ValidationError(
                "NuExtract output must be a JSON object".to_string(),
            ));
        }

        // Check for document_type field
        let doc_type = json.get("document_type").ok_or_else(|| {
            AppError::ValidationError("NuExtract output missing 'document_type' field".to_string())
        })?;

        if !doc_type.is_string() {
            return Err(AppError::ValidationError(
                "'document_type' field must be a string".to_string(),
            ));
        }

        // Check for document_id field (required by all taxonomy types)
        json.get("document_id").ok_or_else(|| {
            AppError::ValidationError("NuExtract output missing 'document_id' field".to_string())
        })?;

        Ok(())
    }
}

/// Result of batch processing multiple taxonomy documents
#[derive(Debug)]
pub struct BatchProcessingResult {
    pub total: usize,
    pub successful: usize,
    pub failed: usize,
    pub responses: Vec<TaxonomyResponse>,
    pub errors: Vec<BatchProcessingError>,
}

#[derive(Debug)]
pub struct BatchProcessingError {
    pub index: usize,
    pub error: String,
}
