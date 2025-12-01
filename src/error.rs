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
    #[allow(dead_code)]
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
    #[allow(dead_code)]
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

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

    #[test]
    fn test_app_error_status_codes() {
        // Test S3Error maps to INTERNAL_SERVER_ERROR
        let error = AppError::S3Error("S3 failed".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        // Test InvalidFile maps to BAD_REQUEST
        let error = AppError::InvalidFile("Invalid file".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        // Test FileTooLarge maps to PAYLOAD_TOO_LARGE
        let error = AppError::FileTooLarge("File too large".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);

        // Test ConfigError maps to INTERNAL_SERVER_ERROR
        let error = AppError::ConfigError("Config error".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        // Test ExternalApiError maps to BAD_GATEWAY
        let error = AppError::ExternalApiError("API error".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::BAD_GATEWAY);

        // Test ValidationError maps to BAD_REQUEST
        let error = AppError::ValidationError("Validation failed".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        // Test InternalError maps to INTERNAL_SERVER_ERROR
        let error = AppError::InternalError("Internal error".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        // Test NotFound maps to NOT_FOUND
        let error = AppError::NotFound("Not found".to_string());
        let response = error.into_response();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn test_error_display() {
        let error = AppError::S3Error("Upload failed".to_string());
        assert_eq!(error.to_string(), "S3 upload failed: Upload failed");

        let error = AppError::InvalidFile("Bad format".to_string());
        assert_eq!(error.to_string(), "Invalid file: Bad format");

        let error = AppError::ValidationError("Missing field".to_string());
        assert_eq!(error.to_string(), "Validation error: Missing field");
    }

    #[test]
    fn test_from_anyhow_error() {
        let anyhow_error = anyhow::anyhow!("Something went wrong");
        let app_error: AppError = anyhow_error.into();

        match app_error {
            AppError::InternalError(msg) => {
                assert_eq!(msg, "Something went wrong");
            }
            _ => panic!("Expected InternalError"),
        }
    }
}
