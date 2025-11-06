use crate::services::{
    arda_api::ArdaApiClient, document_db::DocumentDbService, modal_extract::ModalExtractClient,
    modal_ocr::ModalOcrClient, orchestrator::PipelineOrchestrator, s3::S3Service,
};

/// Centralized application state shared across all routes
///
/// Contains all services needed for document ingestion and processing.
/// This is passed to the Axum router as shared state.
#[derive(Clone)]
pub struct AppState {
    /// S3 service for document storage
    pub s3_service: S3Service,

    /// Document database service for tracking pipeline status
    pub document_db: DocumentDbService,

    /// Modal OCR client for text extraction
    pub modal_ocr: ModalOcrClient,

    /// Modal NuExtract client for structured extraction
    pub modal_extract: ModalExtractClient,

    /// ARDA Credit Server API client for PostgreSQL insertion
    pub arda_api: ArdaApiClient,

    /// Pipeline orchestrator for coordinating OCR and extraction workflow
    pub orchestrator: PipelineOrchestrator,
}

impl AppState {
    /// Create new application state with all services
    pub fn new(
        s3_service: S3Service,
        document_db: DocumentDbService,
        modal_ocr: ModalOcrClient,
        modal_extract: ModalExtractClient,
        arda_api: ArdaApiClient,
        orchestrator: PipelineOrchestrator,
    ) -> Self {
        Self {
            s3_service,
            document_db,
            modal_ocr,
            modal_extract,
            arda_api,
            orchestrator,
        }
    }
}
