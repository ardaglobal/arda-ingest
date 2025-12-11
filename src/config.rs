use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub s3: S3Config,
    pub arda_api: ArdaApiConfig,
    #[allow(dead_code)]
    pub surrealdb: SurrealDbConfig,
    pub surrealdb_docs: SurrealDbConfig,
    pub modal: ModalConfig,
    pub cloudflare_gateway: CloudflareAIGatewayConfig,
    pub nuextract: NuExtractConfig,
    pub openrouter: OpenRouterConfig,
    #[allow(dead_code)]
    pub default_originator_id: Option<uuid::Uuid>,
}

#[derive(Debug, Clone)]
pub struct ArdaApiConfig {
    pub base_url: String,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SurrealDbConfig {
    pub url: String,
    pub namespace: String,
    pub database: String,
    pub username: Option<String>,
    pub password: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ModalConfig {
    #[allow(dead_code)]
    pub ocr_endpoint: String,
    #[allow(dead_code)]
    pub extract_endpoint: String,
    #[allow(dead_code)]
    pub embedding_endpoint: String,
    pub ocr_health_endpoint: String,
    pub extract_health_endpoint: String,
    pub embedding_health_endpoint: String,
}

#[derive(Debug, Clone)]
pub struct CloudflareAIGatewayConfig {
    pub gateway_token: String,
    pub deepinfra_api_key: String,
    pub account_id: String,
    pub gateway_id: String,
    pub embedding_model: String,
    pub ocr_model: String,
    pub gateway_base_url: String,
}

#[derive(Debug, Clone)]
pub struct NuExtractConfig {
    pub api_key: String,
    pub base_url: String,
    pub project_id: String,
}

#[derive(Debug, Clone)]
pub struct OpenRouterConfig {
    pub api_key: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct S3Config {
    pub bucket_name: String,
    pub bucket_arn: Option<String>, // AWS ARN for the bucket (e.g., arn:aws:s3:::arda-idr-local)
    pub region: String,
    pub endpoint: Option<String>, // For LocalStack
    pub use_path_style: bool,     // Required for LocalStack
}

impl Config {
    pub fn from_env() -> Result<Self, anyhow::Error> {
        dotenv::dotenv().ok();

        Ok(Config {
            server: ServerConfig {
                host: env::var("SERVER_HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
                port: env::var("SERVER_PORT")
                    .unwrap_or_else(|_| "5678".to_string())
                    .parse()?,
            },
            s3: S3Config {
                bucket_name: env::var("S3_BUCKET_NAME").expect("S3_BUCKET_NAME must be set"),
                bucket_arn: env::var("S3_BUCKET_ARN").ok(),
                region: env::var("AWS_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
                endpoint: env::var("S3_ENDPOINT").ok(),
                use_path_style: env::var("S3_USE_PATH_STYLE")
                    .unwrap_or_else(|_| "false".to_string())
                    .parse()
                    .unwrap_or(false),
            },
            arda_api: ArdaApiConfig {
                base_url: env::var("ARDA_API_BASE_URL")
                    .unwrap_or_else(|_| "https://api.arda.credit".to_string()),
                api_key: env::var("ARDA_API_KEY").ok(),
            },
            surrealdb: SurrealDbConfig {
                url: env::var("SURREALDB_URL")
                    .unwrap_or_else(|_| "ws://localhost:8000".to_string()),
                namespace: env::var("SURREALDB_NAMESPACE").unwrap_or_else(|_| "local".to_string()),
                database: env::var("SURREALDB_DATABASE").unwrap_or_else(|_| "taxonomy".to_string()),
                username: env::var("SURREALDB_USERNAME")
                    .ok()
                    .filter(|s| !s.is_empty()),
                password: env::var("SURREALDB_PASSWORD")
                    .ok()
                    .filter(|s| !s.is_empty()),
            },
            surrealdb_docs: SurrealDbConfig {
                url: env::var("SURREALDB_DOCS_URL")
                    .or_else(|_| env::var("SURREALDB_URL"))
                    .unwrap_or_else(|_| "ws://localhost:8000".to_string()),
                namespace: env::var("SURREALDB_DOCS_NAMESPACE")
                    .or_else(|_| env::var("SURREALDB_NAMESPACE"))
                    .unwrap_or_else(|_| "local".to_string()),
                database: env::var("SURREALDB_DOCS_DATABASE")
                    .unwrap_or_else(|_| "documents".to_string()),
                username: env::var("SURREALDB_DOCS_USERNAME")
                    .or_else(|_| env::var("SURREALDB_USERNAME"))
                    .ok()
                    .filter(|s| !s.is_empty()),
                password: env::var("SURREALDB_DOCS_PASSWORD")
                    .or_else(|_| env::var("SURREALDB_PASSWORD"))
                    .ok()
                    .filter(|s| !s.is_empty()),
            },
            modal: ModalConfig {
                ocr_endpoint: env::var("MODAL_OCR_ENDPOINT")
                    .expect("MODAL_OCR_ENDPOINT must be set"),
                extract_endpoint: env::var("MODAL_EXTRACT_ENDPOINT")
                    .expect("MODAL_EXTRACT_ENDPOINT must be set"),
                embedding_endpoint: env::var("MODAL_EMBEDDING_ENDPOINT")
                    .expect("MODAL_EMBEDDING_ENDPOINT must be set"),
                ocr_health_endpoint: env::var("MODAL_OCR_HEALTH_ENDPOINT")
                    .unwrap_or_else(|_| "https://ardaglobal--ocr-health.modal.run".to_string()),
                extract_health_endpoint: env::var("MODAL_EXTRACT_HEALTH_ENDPOINT").unwrap_or_else(
                    |_| "https://ardaglobal--nuextract-health.modal.run".to_string(),
                ),
                embedding_health_endpoint: env::var("MODAL_EMBEDDING_HEALTH_ENDPOINT")
                    .unwrap_or_else(|_| "https://ardaglobal--health.modal.run".to_string()),
            },
            cloudflare_gateway: CloudflareAIGatewayConfig {
                gateway_token: env::var("CLOUDFLARE_AI_GATEWAY_TOKEN")
                    .expect("CLOUDFLARE_AI_GATEWAY_TOKEN must be set"),
                deepinfra_api_key: env::var("DEEPINFRA_API_KEY")
                    .expect("DEEPINFRA_API_KEY must be set"),
                account_id: env::var("CLOUDFLARE_ACCOUNT_ID")
                    .unwrap_or_else(|_| "2de868ad9edb1b11250bc516705e1639".to_string()),
                gateway_id: env::var("CLOUDFLARE_GATEWAY_ID").unwrap_or_else(|_| "aig".to_string()),
                embedding_model: env::var("EMBEDDING_MODEL")
                    .unwrap_or_else(|_| "Qwen/Qwen3-Embedding-8B".to_string()),
                ocr_model: env::var("OCR_MODEL").unwrap_or_else(|_| {
                    "custom-deepinfra/PaddlePaddle/PaddleOCR-VL-0.9B".to_string()
                }),
                gateway_base_url: env::var("CLOUDFLARE_AI_GATEWAY_BASE_URL")
                    .unwrap_or_else(|_| "gateway.ai.cloudflare.com".to_string()),
            },
            nuextract: NuExtractConfig {
                api_key: env::var("NUEXTRACT_API_KEY").expect("NUEXTRACT_API_KEY must be set"),
                base_url: env::var("NUEXTRACT_BASE_URL")
                    .unwrap_or_else(|_| "https://nuextract.ai/api".to_string()),
                project_id: env::var("NUEXTRACT_PROJECT_ID")
                    .expect("NUEXTRACT_PROJECT_ID must be set"),
            },
            openrouter: OpenRouterConfig {
                api_key: env::var("OPENROUTER_API_KEY").expect("OPENROUTER_API_KEY must be set"),
                model: env::var("OPENROUTER_MODEL").ok(),
            },
            default_originator_id: env::var("DEFAULT_ORIGINATOR_ID")
                .ok()
                .and_then(|s| uuid::Uuid::parse_str(&s).ok()),
        })
    }
}
