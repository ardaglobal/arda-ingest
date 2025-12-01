use crate::{
    config::Config,
    services::{
        arda_api::ArdaApiClient, batch_processor::BatchProcessor, company_service::CompanyService,
        deal_transformer::DealTransformer, document_db::DocumentDbService,
        field_mapper::FieldMapperService, modal_embedding::ModalEmbeddingClient,
        modal_extract::ModalExtractClient, modal_ocr::ModalOcrClient, openrouter::OpenRouterClient,
        orchestrator::PipelineOrchestrator, s3::S3Service, semantic_search::SemanticSearchService,
        task_registry::TaskRegistry,
    },
};

/// Builder for AppState to avoid too many constructor arguments
pub struct AppStateBuilder {
    pub config: Option<Config>,
    pub s3_service: Option<S3Service>,
    pub document_db: Option<DocumentDbService>,
    pub modal_ocr: Option<ModalOcrClient>,
    pub modal_extract: Option<ModalExtractClient>,
    pub modal_embedding: Option<ModalEmbeddingClient>,
    pub arda_api: Option<ArdaApiClient>,
    pub company_service: Option<CompanyService>,
    pub deal_transformer: Option<DealTransformer>,
    pub orchestrator: Option<PipelineOrchestrator>,
    pub batch_processor: Option<BatchProcessor>,
    pub openrouter: Option<OpenRouterClient>,
    pub semantic_search: Option<SemanticSearchService>,
    pub field_mapper: Option<FieldMapperService>,
    pub task_registry: Option<TaskRegistry>,
}

impl Default for AppStateBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl AppStateBuilder {
    pub fn new() -> Self {
        Self {
            config: None,
            s3_service: None,
            document_db: None,
            modal_ocr: None,
            modal_extract: None,
            modal_embedding: None,
            arda_api: None,
            company_service: None,
            deal_transformer: None,
            orchestrator: None,
            batch_processor: None,
            openrouter: None,
            semantic_search: None,
            field_mapper: None,
            task_registry: None,
        }
    }

    pub fn config(mut self, config: Config) -> Self {
        self.config = Some(config);
        self
    }

    pub fn s3_service(mut self, s3_service: S3Service) -> Self {
        self.s3_service = Some(s3_service);
        self
    }

    pub fn document_db(mut self, document_db: DocumentDbService) -> Self {
        self.document_db = Some(document_db);
        self
    }

    pub fn modal_ocr(mut self, modal_ocr: ModalOcrClient) -> Self {
        self.modal_ocr = Some(modal_ocr);
        self
    }

    pub fn modal_extract(mut self, modal_extract: ModalExtractClient) -> Self {
        self.modal_extract = Some(modal_extract);
        self
    }

    pub fn modal_embedding(mut self, modal_embedding: ModalEmbeddingClient) -> Self {
        self.modal_embedding = Some(modal_embedding);
        self
    }

    pub fn arda_api(mut self, arda_api: ArdaApiClient) -> Self {
        self.arda_api = Some(arda_api);
        self
    }

    pub fn company_service(mut self, company_service: CompanyService) -> Self {
        self.company_service = Some(company_service);
        self
    }

    pub fn deal_transformer(mut self, deal_transformer: DealTransformer) -> Self {
        self.deal_transformer = Some(deal_transformer);
        self
    }

    pub fn orchestrator(mut self, orchestrator: PipelineOrchestrator) -> Self {
        self.orchestrator = Some(orchestrator);
        self
    }

    pub fn batch_processor(mut self, batch_processor: BatchProcessor) -> Self {
        self.batch_processor = Some(batch_processor);
        self
    }

    pub fn openrouter(mut self, openrouter: OpenRouterClient) -> Self {
        self.openrouter = Some(openrouter);
        self
    }

    pub fn semantic_search(mut self, semantic_search: SemanticSearchService) -> Self {
        self.semantic_search = Some(semantic_search);
        self
    }

    pub fn field_mapper(mut self, field_mapper: FieldMapperService) -> Self {
        self.field_mapper = Some(field_mapper);
        self
    }

    pub fn task_registry(mut self, task_registry: TaskRegistry) -> Self {
        self.task_registry = Some(task_registry);
        self
    }

    pub fn build(self) -> AppState {
        AppState {
            config: self.config.expect("config is required"),
            s3_service: self.s3_service.expect("s3_service is required"),
            document_db: self.document_db.expect("document_db is required"),
            modal_ocr: self.modal_ocr.expect("modal_ocr is required"),
            modal_extract: self.modal_extract.expect("modal_extract is required"),
            modal_embedding: self.modal_embedding.expect("modal_embedding is required"),
            arda_api: self.arda_api.expect("arda_api is required"),
            company_service: self.company_service.expect("company_service is required"),
            deal_transformer: self.deal_transformer.expect("deal_transformer is required"),
            orchestrator: self.orchestrator.expect("orchestrator is required"),
            batch_processor: self.batch_processor.expect("batch_processor is required"),
            openrouter: self.openrouter.expect("openrouter is required"),
            semantic_search: self.semantic_search.expect("semantic_search is required"),
            field_mapper: self.field_mapper.expect("field_mapper is required"),
            task_registry: self.task_registry.expect("task_registry is required"),
        }
    }
}

/// Centralized application state shared across all routes
///
/// Contains all services needed for document ingestion and processing.
/// This is passed to the Axum router as shared state.
#[derive(Clone)]
pub struct AppState {
    /// Application configuration
    #[allow(dead_code)]
    pub config: Config,

    /// S3 service for document storage
    pub s3_service: S3Service,

    /// Document database service for tracking pipeline status
    pub document_db: DocumentDbService,

    /// Modal OCR client for text extraction
    #[allow(dead_code)]
    pub modal_ocr: ModalOcrClient,

    /// Modal NuExtract client for structured extraction
    #[allow(dead_code)]
    pub modal_extract: ModalExtractClient,

    /// Modal embedding client for generating text embeddings
    #[allow(dead_code)]
    pub modal_embedding: ModalEmbeddingClient,

    /// ARDA Credit Server API client for PostgreSQL insertion
    #[allow(dead_code)]
    pub arda_api: ArdaApiClient,

    /// Company service for managing company lookups and creation
    #[allow(dead_code)]
    pub company_service: CompanyService,

    /// Deal transformer for converting extracted deal data to loan tape format
    #[allow(dead_code)]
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

    /// Task registry for tracking and canceling background processing tasks
    pub task_registry: TaskRegistry,
}

impl AppState {
    // Constructor removed - use AppStateBuilder instead
}
