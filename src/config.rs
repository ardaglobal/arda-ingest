use std::env;

use crate::models::document::DocumentType;

#[derive(Debug, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub s3: S3Config,
    pub arda_api: ArdaApiConfig,
    pub surrealdb: SurrealDbConfig,
    pub cloudflare_gateway: CloudflareAIGatewayConfig,
    pub nuextract: NuExtractConfig,
    pub openrouter: OpenRouterConfig,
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
    pub project_ids: DocumentTypeProjectIds,
}

#[derive(Debug, Clone)]
pub struct DocumentTypeProjectIds {
    pub credit_agreement: Option<String>,
    pub collateral: Option<String>,     // Separate collateral extraction project
    pub covenants: Option<String>,      // Separate covenant extraction project
    pub fee_letter: Option<String>,
    pub security_agreement: Option<String>,
    pub guaranty: Option<String>,
    pub assignment: Option<String>,
    pub participation: Option<String>,
    pub legal_opinion: Option<String>,
    pub generic: Option<String>,        // Optional fallback (no longer required)
}

impl DocumentTypeProjectIds {
    /// Get all project IDs for Credit Agreement extraction (3 projects in parallel)
    pub fn get_credit_agreement_projects(&self) -> Vec<&str> {
        let mut projects = Vec::new();

        // Main credit agreement extraction
        if let Some(ref ca_id) = self.credit_agreement {
            projects.push(ca_id.as_str());
        }

        // Collateral extraction
        if let Some(ref coll_id) = self.collateral {
            projects.push(coll_id.as_str());
        }

        // Covenant extraction
        if let Some(ref cov_id) = self.covenants {
            projects.push(cov_id.as_str());
        }

        // Ensure at least one project is configured
        if projects.is_empty() {
            panic!(
                "No Credit Agreement project IDs configured. Set at least one of: \
                CREDIT_AGREEMENT_PROJECT_ID, COLLATERAL_PROJECT_ID, COVENANTS_PROJECT_ID"
            );
        }

        projects
    }
}

impl DocumentTypeProjectIds {
    /// Get the project ID for a given document type
    /// Panics if the project ID is not configured for the document type
    pub fn get_project_id(&self, doc_type: DocumentType) -> &str {
        match doc_type {
            DocumentType::CreditAgreement => {
                self.credit_agreement.as_deref()
                    .expect("CREDIT_AGREEMENT_PROJECT_ID must be set for credit agreement extraction")
            }
            DocumentType::FeeLetter => {
                self.fee_letter.as_deref()
                    .or(self.generic.as_deref())
                    .expect("FEE_LETTER_PROJECT_ID or generic project must be set")
            }
            DocumentType::SecurityAgreement => {
                self.security_agreement.as_deref()
                    .or(self.generic.as_deref())
                    .expect("SECURITY_AGREEMENT_PROJECT_ID or generic project must be set")
            }
            DocumentType::Guaranty => {
                self.guaranty.as_deref()
                    .or(self.generic.as_deref())
                    .expect("GUARANTY_PROJECT_ID or generic project must be set")
            }
            DocumentType::Assignment => {
                self.assignment.as_deref()
                    .or(self.generic.as_deref())
                    .expect("ASSIGNMENT_PROJECT_ID or generic project must be set")
            }
            DocumentType::Participation => {
                self.participation.as_deref()
                    .or(self.generic.as_deref())
                    .expect("PARTICIPATION_PROJECT_ID or generic project must be set")
            }
            DocumentType::LegalOpinion => {
                self.legal_opinion.as_deref()
                    .or(self.generic.as_deref())
                    .expect("LEGAL_OPINION_PROJECT_ID or generic project must be set")
            }
            DocumentType::Generic => {
                self.generic.as_deref()
                    .expect("Generic project ID must be set for generic document type")
            }
        }
    }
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
                project_ids: DocumentTypeProjectIds {
                    // Generic project is now optional (no longer required)
                    generic: env::var("NUEXTRACT_PROJECT_ID_GENERIC")
                        .or_else(|_| env::var("NUEXTRACT_PROJECT_ID"))
                        .ok(),

                    // Credit Agreement extraction projects (3 separate projects)
                    credit_agreement: env::var("CREDIT_AGREEMENT_PROJECT_ID")
                        .or_else(|_| env::var("NUEXTRACT_PROJECT_ID_CREDIT_AGREEMENT"))
                        .ok(),
                    collateral: env::var("COLLATERAL_PROJECT_ID").ok(),
                    covenants: env::var("COVENANTS_PROJECT_ID").ok(),

                    // Other document types
                    fee_letter: env::var("NUEXTRACT_PROJECT_ID_FEE_LETTER").ok(),
                    security_agreement: env::var("NUEXTRACT_PROJECT_ID_SECURITY_AGREEMENT").ok(),
                    guaranty: env::var("NUEXTRACT_PROJECT_ID_GUARANTY").ok(),
                    assignment: env::var("NUEXTRACT_PROJECT_ID_ASSIGNMENT").ok(),
                    participation: env::var("NUEXTRACT_PROJECT_ID_PARTICIPATION").ok(),
                    legal_opinion: env::var("NUEXTRACT_PROJECT_ID_LEGAL_OPINION").ok(),
                },
            },
            openrouter: OpenRouterConfig {
                api_key: env::var("OPENROUTER_API_KEY").expect("OPENROUTER_API_KEY must be set"),
                model: env::var("OPENROUTER_MODEL").ok(),
            },
        })
    }
}
