mod config;
mod error;
mod models;
mod routes;
mod services;
mod state;
mod utils;

use axum::{
    extract::DefaultBodyLimit,
    routing::{delete, get, post},
    Router,
};
use tower_http::{cors::CorsLayer, limit::RequestBodyLimitLayer, trace::TraceLayer};
use tracing::{info, warn};
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use std::sync::Arc;
use std::{fs::OpenOptions, io::Write};

use crate::{
    config::Config,
    models::{
        document::{BatchUploadResponse, DocumentResponse, DocumentStatus},
        pipeline::{DocumentStatusResponse, PipelineStatus},
    },
    routes::{
        admin::update_document_status,
        chat::{chat_with_document, generate_priority_tasks, get_embeddings, get_extraction},
        correlation::{
            confirm_association, create_manual_association, get_document_associations,
            get_entry_associations, list_associations, reject_association, suggest_matches,
        },
        deal::{confirm_deal, get_deal_preview},
        document::cancel_document,
        extraction::{confirm_extraction, skip_insertion},
        field_mapping::{
            apply_field_mappings, confirm_document_mappings, export_training_data,
            list_field_mappings, preview_field_mappings,
        },
        loan_tape::{get_entries_by_source, get_loan_tape_entry, list_loan_tape_entries},
        status::{
            get_batch_document_status, get_document_status, list_documents,
            list_documents_by_status,
        },
        upload::{upload_document, upload_documents_batch},
    },
    services::{
        arda_api::ArdaApiClient,
        batch_processor::BatchProcessor,
        cleanup::{CleanupConfig, CleanupService},
        document_db::DocumentDbService,
        embedding::EmbeddingClient,
        extract::ExtractClient,
        field_mapper::FieldMapperService,
        ocr::OcrClient,
        openrouter::OpenRouterClient,
        orchestrator::PipelineOrchestrator,
        s3::S3Service,
        semantic_search::SemanticSearchService,
    },
    state::AppState,
};

#[derive(OpenApi)]
#[openapi(
    paths(
        routes::upload::upload_document,
        routes::upload::upload_documents_batch,
        routes::status::get_document_status,
        routes::status::get_batch_document_status,
        routes::status::list_documents_by_status,
        routes::status::list_documents,
        routes::document::cancel_document,
        routes::extraction::confirm_extraction,
        routes::extraction::skip_insertion,
        routes::deal::get_deal_preview,
        routes::deal::confirm_deal,
        routes::field_mapping::preview_field_mappings,
        routes::field_mapping::confirm_document_mappings,
        routes::correlation::suggest_matches,
        routes::correlation::confirm_association,
        routes::correlation::reject_association,
        routes::correlation::create_manual_association,
        routes::correlation::list_associations,
        routes::correlation::get_document_associations,
        routes::correlation::get_entry_associations,
        routes::loan_tape::get_loan_tape_entry,
        routes::loan_tape::list_loan_tape_entries,
        routes::loan_tape::get_entries_by_source,
        routes::covenant::list_covenants,
        routes::covenant::list_document_covenants,
        routes::covenant::reprocess_covenants,
        routes::covenant::reextract_document,
        routes::collateral::list_collaterals,
        routes::collateral::list_document_collaterals,
        routes::collateral::reprocess_collaterals,
        routes::collateral::list_collateral_items,
        routes::collateral::list_document_collateral_items,
        health_check,
    ),
    components(
        schemas(
            DocumentResponse,
            BatchUploadResponse,
            DocumentStatus,
            DocumentStatusResponse,
            PipelineStatus,
            crate::models::progress::ProcessingProgress,
            crate::models::progress::ProcessingStep,
            crate::models::correlation::DocumentLoanTapeAssociation,
            crate::models::correlation::MatchingSignal,
            crate::models::correlation::DataDifference,
            crate::models::correlation::AssociationStatus,
            crate::models::correlation::AssociationType,
            crate::models::correlation::DifferenceSeverity,
            crate::models::correlation::MatchConfidence,
            crate::models::correlation::CreateManualAssociationRequest,
            crate::models::correlation::GetMatchSuggestionsRequest,
            crate::models::correlation::MatchSuggestionsResponse,
            crate::models::correlation::DocumentMatchSuggestions,
            crate::models::correlation::AssociationActionResponse,
            crate::models::correlation::ListAssociationsResponse,
            crate::models::loan_tape::LoanTapeEntry,
            crate::models::loan_tape::LoanTapeEntryData,
            crate::models::loan_tape::LoanTapeEntriesResponse,
            crate::models::loan_tape::CorrelationStatus,
            crate::models::covenant::CovenantQueryResponse,
            crate::models::collateral::CollateralQueryResponse,
            crate::routes::document::CancelResponse,
            crate::routes::field_mapping::ConfirmDocumentMappingsRequest,
        )
    ),
    tags(
        (name = "documents", description = "Document upload and status tracking"),
        (name = "deals", description = "Deal extraction and loan tape creation"),
        (name = "field-mappings", description = "Intelligent CSV field mapping for loan tapes"),
        (name = "correlation", description = "Document-to-loan-tape correlation and matching"),
        (name = "loan-tapes", description = "Loan tape entry management"),
        (name = "covenants", description = "Covenant query and filtering"),
        (name = "collaterals", description = "Collateral extraction and double-pledge detection"),
        (name = "health", description = "Health check endpoints")
    ),
    info(
        title = "ARDA Ingestion API",
        version = "0.1.0",
        description = "API for uploading documents to the ARDA ingestion pipeline and extracting deal information",
        contact(
            name = "ARDA Team",
            email = "support@arda.example.com"
        )
    )
)]
struct ApiDoc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing with both console and file output
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| "arda_ingest=debug,tower_http=debug".into());

    // Create a file appender that writes to ./logs directory with daily rotation
    let file_appender = tracing_appender::rolling::daily("./logs", "arda-ingest.log");
    let (non_blocking_file, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt::layer().with_writer(std::io::stdout)) // Console output
        .with(fmt::layer().with_writer(non_blocking_file).with_ansi(false)) // File output (no ANSI colors)
        .init();

    info!("Logging initialized - writing to console and ./logs/arda-ingest.log");
    // #region agent log
    {
        let payload = serde_json::json!({
            "sessionId": "debug-session",
            "runId": "startup",
            "hypothesisId": "H_startup",
            "location": "src/main.rs:startup",
            "message": "server startup - debug logger sanity check",
            "data": {
                "cwd_hint": "/Users/horizon/Desktop/work/arda-ingest",
            },
            "timestamp": chrono::Utc::now().timestamp_millis(),
        });
        let _ = std::fs::create_dir_all("/Users/horizon/Desktop/work/arda-ingest/.cursor");
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open("/Users/horizon/Desktop/work/arda-ingest/.cursor/debug.log")
        {
            let _ = writeln!(f, "{}", payload);
        }
    }
    // #endregion

    // Initialize rustls crypto provider for SurrealDB WSS connections
    // This must be done before any SurrealDB connections are established
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    info!("Rustls crypto provider initialized");

    // Load configuration
    let config = Config::from_env()?;
    info!("Configuration loaded successfully");

    // Initialize S3 service
    let s3_service = S3Service::new(config.s3.clone()).await?;
    info!("S3 service initialized");

    // Check bucket exists
    if s3_service.check_bucket_exists().await? {
        info!("S3 bucket is accessible");
    } else {
        tracing::warn!("S3 bucket check failed - bucket may not exist yet");
    }

    // Initialize document database service
    let document_db = DocumentDbService::new(config.surrealdb.clone()).await?;
    info!("Document database service initialized");

    // Initialize covenant table indexes
    if let Err(e) = document_db.initialize_covenant_indexes().await {
        warn!(
            "Failed to initialize covenant indexes (may already exist): {}",
            e
        );
    }

    // Initialize OCR client via Cloudflare AI Gateway with PaddleOCR-VL
    let ocr_client = OcrClient::new(config.cloudflare_gateway.clone());
    info!("OCR client initialized via Cloudflare AI Gateway with PaddleOCR-VL");

    // Initialize NuExtract API client
    let extract_client = ExtractClient::new(config.nuextract.clone());
    info!("NuExtract API client initialized");

    // Initialize Embedding client via Cloudflare AI Gateway
    let embedding_client = EmbeddingClient::new(config.cloudflare_gateway.clone());
    info!("Embedding client initialized via Cloudflare AI Gateway");

    // Initialize ARDA Credit Server API client
    let arda_api = ArdaApiClient::new(config.arda_api.clone());
    info!("ARDA Credit Server API client initialized");

    // Initialize cleanup service
    let cleanup_config = CleanupConfig::from_env();
    let cleanup_service = Arc::new(CleanupService::new(
        Arc::new(document_db.clone()),
        Arc::new(s3_service.clone()),
        cleanup_config.clone(),
    ));

    // Spawn cleanup loop as background task if enabled
    if cleanup_config.enabled {
        info!(
            "Starting cleanup service (interval: {} minutes, stuck threshold: {} hours)",
            cleanup_config.cleanup_interval_minutes, cleanup_config.stuck_threshold_hours
        );
        let cleanup_clone = cleanup_service.clone();
        tokio::spawn(async move {
            cleanup_clone.start_cleanup_loop().await;
        });
        info!("Cleanup service background task started");
    } else {
        info!("Cleanup service disabled");
    }

    // Initialize pipeline orchestrator
    let orchestrator = PipelineOrchestrator::new(
        document_db.clone(),
        ocr_client.clone(),
        extract_client.clone(),
        embedding_client.clone(),
        arda_api.clone(),
        config.nuextract.clone(),
    );
    info!("Pipeline orchestrator initialized");

    // Initialize batch processor with configurable concurrency
    let document_concurrency = std::env::var("DOCUMENT_CONCURRENCY")
        .unwrap_or_else(|_| "5".to_string())
        .parse::<usize>()
        .unwrap_or(5);
    let batch_processor = BatchProcessor::new(orchestrator.clone(), document_concurrency);
    info!(
        "Batch processor initialized with concurrency={}",
        document_concurrency
    );

    // Initialize OpenRouter client
    let openrouter = OpenRouterClient::new(
        config.openrouter.api_key.clone(),
        config.openrouter.model.clone(),
    );
    info!("OpenRouter client initialized");

    // Initialize semantic search service
    let semantic_search =
        SemanticSearchService::new(document_db.get_db_client(), embedding_client.clone());
    info!("Semantic search service initialized");

    // Initialize field mapper service
    let field_mapper = FieldMapperService::new(
        config.surrealdb.clone(),
        extract_client.clone(),
        config.nuextract.clone(),
    )
    .await?;
    info!("Field mapper service initialized");

    // Initialize correlation service for document-to-loan-tape matching
    let correlation_service = crate::services::correlation_service::CorrelationService::new(
        Arc::new(document_db.clone()),
    );
    info!("Correlation service initialized");

    // Create task registry for tracking background tasks
    let task_registry = crate::services::task_registry::TaskRegistry::new();
    info!("Task registry initialized");

    // Create application state
    let app_state = Arc::new(AppState::new(crate::state::AppStateParams {
        s3_service,
        document_db,
        orchestrator,
        batch_processor,
        openrouter,
        semantic_search,
        field_mapper,
        correlation_service,
        task_registry,
    }));
    info!("Application state initialized");

    // Build router
    let app = Router::new()
        // API routes
        .route("/api/v1/documents/upload", post(upload_document))
        .route(
            "/api/v1/documents/upload/batch",
            post(upload_documents_batch),
        )
        .route("/api/v1/documents/:id/status", get(get_document_status))
        .route(
            "/api/v1/documents/batch/status",
            get(get_batch_document_status),
        )
        .route(
            "/api/v1/documents/by-status/:status",
            get(list_documents_by_status),
        )
        .route("/api/v1/documents", get(list_documents))
        .route("/api/v1/documents/:id", delete(cancel_document))
        .route("/api/v1/documents/:id/extraction", get(get_extraction))
        .route(
            "/api/v1/documents/:id/confirm-extraction",
            post(confirm_extraction),
        )
        .route("/api/v1/documents/:id/skip-insertion", post(skip_insertion))
        .route("/api/v1/documents/:id/embeddings", get(get_embeddings))
        .route(
            "/api/v1/documents/:id/generate-tasks",
            post(generate_priority_tasks),
        )
        // Deal extraction routes
        .route("/api/v1/documents/:id/deal-preview", get(get_deal_preview))
        .route("/api/v1/documents/:id/confirm-deal", post(confirm_deal))
        // Admin routes
        .route(
            "/api/v1/admin/documents/:id/status",
            post(update_document_status),
        )
        .route("/api/v1/chat", post(chat_with_document))
        // Field mapping routes
        .route(
            "/api/v1/deal-tape/preview-mapping",
            post(preview_field_mappings),
        )
        .route(
            "/api/v1/deal-tape/apply-mapping",
            post(apply_field_mappings),
        )
        .route(
            "/api/v1/documents/confirm-mappings",
            post(confirm_document_mappings),
        )
        .route("/api/v1/field-mappings", get(list_field_mappings))
        .route(
            "/api/v1/field-mappings/export-training",
            get(export_training_data),
        )
        // Correlation routes
        .route("/api/v1/correlations/suggest", post(suggest_matches))
        .route(
            "/api/v1/correlations/:id/confirm",
            post(confirm_association),
        )
        .route("/api/v1/correlations/:id/reject", post(reject_association))
        .route(
            "/api/v1/correlations/manual",
            post(create_manual_association),
        )
        .route("/api/v1/correlations", get(list_associations))
        .route(
            "/api/v1/correlations/document/:id",
            get(get_document_associations),
        )
        .route(
            "/api/v1/correlations/loan-tape-entry/:id",
            get(get_entry_associations),
        )
        // Loan tape routes
        .route("/api/v1/loan-tapes/entries/:id", get(get_loan_tape_entry))
        .route("/api/v1/loan-tapes/entries", get(list_loan_tape_entries))
        .route(
            "/api/v1/loan-tapes/:source_document_id/entries",
            get(get_entries_by_source),
        )
        // Covenant routes
        .route("/api/v1/covenants", get(routes::covenant::list_covenants))
        .route(
            "/api/v1/documents/:id/covenants",
            get(routes::covenant::list_document_covenants),
        )
        .route(
            "/api/v1/documents/:id/reprocess-covenants",
            post(routes::covenant::reprocess_covenants),
        )
        .route(
            "/api/v1/documents/:id/reextract",
            post(routes::covenant::reextract_document),
        )
        // Collateral routes
        .route(
            "/api/v1/collaterals",
            get(routes::collateral::list_collaterals),
        )
        .route(
            "/api/v1/documents/:id/collaterals",
            get(routes::collateral::list_document_collaterals),
        )
        .route(
            "/api/v1/documents/:id/reprocess-collaterals",
            post(routes::collateral::reprocess_collaterals),
        )
        // Collateral item routes (for double pledge detection)
        .route(
            "/api/v1/collateral-items",
            get(routes::collateral::list_collateral_items),
        )
        .route(
            "/api/v1/documents/:id/collateral-items",
            get(routes::collateral::list_document_collateral_items),
        )
        .route("/health", get(health_check))
        .route("/metrics", get(metrics))
        // Swagger UI
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        // Middleware
        .layer(DefaultBodyLimit::disable())
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(
                    tower_http::trace::DefaultMakeSpan::new().level(tracing::Level::INFO),
                )
                .on_response(
                    tower_http::trace::DefaultOnResponse::new().level(tracing::Level::INFO),
                ),
        )
        .layer(CorsLayer::permissive())
        .layer(RequestBodyLimitLayer::new(1024 * 1024 * 1024)) // 1GB limit
        // State
        .with_state(app_state);

    // Start server
    let addr = format!("{}:{}", config.server.host, config.server.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    info!("Server starting on http://{}", addr);
    info!("API documentation available at http://{}/docs", addr);

    axum::serve(listener, app.into_make_service()).await?;

    Ok(())
}

/// Health check endpoint
///
/// Returns the health status of the service
#[utoipa::path(
    get,
    path = "/health",
    responses(
        (status = 200, description = "Service is healthy", body = String)
    ),
    tag = "health"
)]
async fn health_check() -> &'static str {
    "OK"
}

/// Metrics endpoint stub
///
/// Returns basic metrics (placeholder for future Prometheus integration)
async fn metrics() -> &'static str {
    "# ARDA Ingestion Pipeline Metrics\n# TODO: Implement Prometheus metrics\n"
}
