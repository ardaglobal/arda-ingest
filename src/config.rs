use std::env;

#[derive(Debug, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub s3: S3Config,
    pub arda_api: ArdaApiConfig,
    pub surrealdb: SurrealDbConfig,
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
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct S3Config {
    pub bucket_name: String,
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
                    .unwrap_or_else(|_| "8080".to_string())
                    .parse()?,
            },
            s3: S3Config {
                bucket_name: env::var("S3_BUCKET_NAME")
                    .expect("S3_BUCKET_NAME must be set"),
                region: env::var("AWS_REGION")
                    .unwrap_or_else(|_| "us-east-1".to_string()),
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
                namespace: env::var("SURREALDB_NAMESPACE")
                    .unwrap_or_else(|_| "arda".to_string()),
                database: env::var("SURREALDB_DATABASE")
                    .unwrap_or_else(|_| "arda_taxonomy_structured_json".to_string()),
                username: env::var("SURREALDB_USERNAME").ok(),
                password: env::var("SURREALDB_PASSWORD").ok(),
            },
        })
    }
}
