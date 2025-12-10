use crate::config::ModalConfig;
use reqwest::Client;
use std::time::Duration;
use tracing::{debug, info, warn};

/// Modal heartbeat service to keep serverless functions warm
///
/// Sends periodic health check requests to dedicated health endpoints
/// to prevent cold starts. This is crucial for serverless functions
/// which can take significant time to warm up.
#[derive(Clone)]
pub struct ModalHeartbeatService {
    #[allow(dead_code)]
    client: Client,
    #[allow(dead_code)]
    ocr_health_endpoint: String,
    #[allow(dead_code)]
    extract_health_endpoint: String,
    #[allow(dead_code)]
    embedding_health_endpoint: String,
}

impl ModalHeartbeatService {
    /// Create a new Modal heartbeat service
    pub fn new(config: ModalConfig) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10)) // 10 second timeout for health checks
            .build()
            .expect("Failed to build HTTP client for heartbeat");

        Self {
            client,
            ocr_health_endpoint: config.ocr_health_endpoint,
            extract_health_endpoint: config.extract_health_endpoint,
            embedding_health_endpoint: config.embedding_health_endpoint,
        }
    }

    /// Start the heartbeat loop
    ///
    /// This runs indefinitely, sending heartbeat requests every 10 seconds
    /// to all Modal endpoints. Should be spawned as a background task.
    #[allow(dead_code)]
    pub async fn start_heartbeat_loop(self) {
        info!("Starting Modal heartbeat service (10 second interval)");

        let mut interval = tokio::time::interval(Duration::from_secs(10));

        loop {
            interval.tick().await;

            debug!("Sending heartbeat to Modal health endpoints");

            // Send heartbeats to all health endpoints in parallel
            let ocr_future = self.send_heartbeat("OCR", &self.ocr_health_endpoint);
            let extract_future = self.send_heartbeat("Extract", &self.extract_health_endpoint);
            let embedding_future =
                self.send_heartbeat("Embedding", &self.embedding_health_endpoint);

            // Wait for all heartbeats to complete
            tokio::join!(ocr_future, extract_future, embedding_future);
        }
    }

    /// Send a single heartbeat request to an endpoint
    #[allow(dead_code)]
    async fn send_heartbeat(&self, endpoint_name: &str, url: &str) {
        debug!("Heartbeat -> {} ({})", endpoint_name, url);

        match self.client.get(url).send().await {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    debug!("✓ {} service is warm and ready", endpoint_name);
                } else {
                    warn!(
                        "Heartbeat unexpected status: {} - {} ({})",
                        endpoint_name, status, url
                    );
                }
            }
            Err(e) => {
                // Log but don't fail - endpoint might be temporarily unavailable
                warn!("Heartbeat failed: {} - {} ({})", endpoint_name, e, url);
            }
        }
    }

    /// Perform initial warmup by sending heartbeat to all endpoints once
    #[allow(dead_code)]
    pub async fn warmup(&self) {
        info!("Performing initial Modal endpoint warmup");

        let ocr_future = self.send_heartbeat("OCR", &self.ocr_health_endpoint);
        let extract_future = self.send_heartbeat("Extract", &self.extract_health_endpoint);
        let embedding_future = self.send_heartbeat("Embedding", &self.embedding_health_endpoint);

        tokio::join!(ocr_future, extract_future, embedding_future);

        info!("Initial warmup complete");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_heartbeat_service_creation() {
        let config = ModalConfig {
            ocr_endpoint: "https://test.modal.run/ocr".to_string(),
            extract_endpoint: "https://test.modal.run/extract".to_string(),
            embedding_endpoint: "https://test.modal.run/embed".to_string(),
            ocr_health_endpoint: "https://test.modal.run/ocr-health".to_string(),
            extract_health_endpoint: "https://test.modal.run/extract-health".to_string(),
            embedding_health_endpoint: "https://test.modal.run/embed-health".to_string(),
        };

        let service = ModalHeartbeatService::new(config);
        assert_eq!(
            service.ocr_health_endpoint,
            "https://test.modal.run/ocr-health"
        );
        assert_eq!(
            service.extract_health_endpoint,
            "https://test.modal.run/extract-health"
        );
        assert_eq!(
            service.embedding_health_endpoint,
            "https://test.modal.run/embed-health"
        );
    }
}
