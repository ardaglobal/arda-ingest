mod config;
mod error;
mod models;
mod routes;
mod services;

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::{cors::CorsLayer, limit::RequestBodyLimitLayer, trace::TraceLayer};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    config::Config,
    models::document::{DocumentResponse, DocumentStatus},
    routes::upload::upload_document,
    services::s3::S3Service,
};

#[derive(OpenApi)]
#[openapi(
    paths(
        routes::upload::upload_document,
        health_check,
    ),
    components(
        schemas(DocumentResponse, DocumentStatus)
    ),
    tags(
        (name = "documents", description = "Document upload and management"),
        (name = "health", description = "Health check endpoints")
    ),
    info(
        title = "ARDA Ingestion API",
        version = "0.1.0",
        description = "API for uploading documents to the ARDA ingestion pipeline",
        contact(
            name = "ARDA Team",
            email = "support@arda.example.com"
        )
    )
)]
struct ApiDoc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "arda_ingest=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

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

    // Build router
    let app = Router::new()
        // API routes
        .route("/api/v1/documents/upload", post(upload_document))
        .route("/health", get(health_check))
        // Swagger UI
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        // Middleware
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
        .with_state(s3_service);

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
