use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("S3 upload failed: {0}")]
    S3Error(String),

    #[error("Invalid file: {0}")]
    InvalidFile(String),

    #[error("File too large: {0}")]
    FileTooLarge(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("External API error: {0}")]
    ExternalApiError(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("Internal server error: {0}")]
    InternalError(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Missing required header: {0}")]
    MissingHeader(String),

    #[error("Processing cancelled for document {0}")]
    Cancelled(uuid::Uuid),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_message) = match self {
            AppError::S3Error(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            AppError::InvalidFile(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::FileTooLarge(msg) => (StatusCode::PAYLOAD_TOO_LARGE, msg),
            AppError::ConfigError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            AppError::ExternalApiError(msg) => (StatusCode::BAD_GATEWAY, msg),
            AppError::ValidationError(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::InternalError(msg) => (StatusCode::INTERNAL_SERVER_ERROR, msg),
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg),
            AppError::MissingHeader(msg) => (StatusCode::BAD_REQUEST, msg),
            AppError::Cancelled(id) => (
                StatusCode::SERVICE_UNAVAILABLE,
                format!("Processing cancelled for document {}", id),
            ),
        };

        let body = Json(json!({
            "error": error_message,
            "status": status.as_u16(),
        }));

        (status, body).into_response()
    }
}

// Convenience conversion from anyhow::Error
impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        AppError::InternalError(err.to_string())
    }
}
