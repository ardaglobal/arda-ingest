#![allow(dead_code)]

use std::sync::Arc;

use crate::{
    config::Config,
    services::{
        arda_api::ArdaApiClient, batch_processor::BatchProcessor, company_service::CompanyService,
        correlation_service::CorrelationService, deal_transformer::DealTransformer,
        document_db::DocumentDbService, field_mapper::FieldMapperService,
        modal_embedding::ModalEmbeddingClient, modal_extract::ModalExtractClient,
        modal_ocr::ModalOcrClient, openrouter::OpenRouterClient,
        orchestrator::PipelineOrchestrator, s3::S3Service, semantic_search::SemanticSearchService,
        surrealdb_taxonomy::SurrealDbTaxonomyService, task_registry::TaskRegistry,
    },
};

/// Centralized application state shared across all routes
///
/// Contains all services needed for document ingestion and processing.
/// This is passed to the Axum router as shared state.
#[derive(Clone)]
pub struct AppState {
    /// Application configuration
    pub config: Config,

    /// S3 service for document storage
    pub s3_service: S3Service,

    /// Document database service for tracking pipeline status
    pub document_db: DocumentDbService,

    /// Modal OCR client for text extraction
    pub modal_ocr: ModalOcrClient,

    /// Modal NuExtract client for structured extraction
    pub modal_extract: ModalExtractClient,

    /// Modal embedding client for generating text embeddings
    pub modal_embedding: ModalEmbeddingClient,

    /// ARDA Credit Server API client for PostgreSQL insertion
    pub arda_api: ArdaApiClient,

    /// Company service for managing company lookups and creation
    pub company_service: CompanyService,

    /// Deal transformer for converting extracted deal data to loan tape format
    pub deal_transformer: DealTransformer,

    /// Pipeline orchestrator for coordinating OCR, extraction, and embedding workflow
    pub orchestrator: PipelineOrchestrator,

    /// Batch processor for handling multiple document uploads with bounded concurrency
    pub batch_processor: BatchProcessor,

    /// OpenRouter client for AI inference
    pub openrouter: OpenRouterClient,

    /// Semantic search service for vector similarity queries
    pub semantic_search: SemanticSearchService,

    /// Field mapping service for intelligent CSV column mapping
    pub field_mapper: FieldMapperService,

    /// Correlation service for matching documents to loan tape entries
    pub correlation_service: CorrelationService,

    /// Task registry for tracking and canceling background processing tasks
    pub task_registry: TaskRegistry,

    /// SurrealDB taxonomy service for querying covenant and taxonomy data
    pub taxonomy_service: Arc<SurrealDbTaxonomyService>,
}

impl AppState {
    /// Create new application state with all services
    pub fn new(
        config: Config,
        s3_service: S3Service,
        document_db: DocumentDbService,
        modal_ocr: ModalOcrClient,
        modal_extract: ModalExtractClient,
        modal_embedding: ModalEmbeddingClient,
        arda_api: ArdaApiClient,
        company_service: CompanyService,
        deal_transformer: DealTransformer,
        orchestrator: PipelineOrchestrator,
        batch_processor: BatchProcessor,
        openrouter: OpenRouterClient,
        semantic_search: SemanticSearchService,
        field_mapper: FieldMapperService,
        correlation_service: CorrelationService,
        task_registry: TaskRegistry,
        taxonomy_service: Arc<SurrealDbTaxonomyService>,
    ) -> Self {
        Self {
            config,
            s3_service,
            document_db,
            modal_ocr,
            modal_extract,
            modal_embedding,
            arda_api,
            company_service,
            deal_transformer,
            orchestrator,
            batch_processor,
            openrouter,
            semantic_search,
            field_mapper,
            correlation_service,
            task_registry,
            taxonomy_service,
        }
    }
}
