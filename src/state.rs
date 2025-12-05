use crate::services::{
    batch_processor::BatchProcessor, correlation_service::CorrelationService,
    document_db::DocumentDbService, field_mapper::FieldMapperService, openrouter::OpenRouterClient,
    orchestrator::PipelineOrchestrator, s3::S3Service, semantic_search::SemanticSearchService,
    task_registry::TaskRegistry,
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
}

impl AppState {
    /// Create new application state with all services
    pub fn new(
        s3_service: S3Service,
        document_db: DocumentDbService,
        orchestrator: PipelineOrchestrator,
        batch_processor: BatchProcessor,
        openrouter: OpenRouterClient,
        semantic_search: SemanticSearchService,
        field_mapper: FieldMapperService,
        correlation_service: CorrelationService,
        task_registry: TaskRegistry,
    ) -> Self {
        Self {
            s3_service,
            document_db,
            orchestrator,
            batch_processor,
            openrouter,
            semantic_search,
            field_mapper,
            correlation_service,
            task_registry,
        }
    }
}
