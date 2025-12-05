use aws_config::BehaviorVersion;
use aws_sdk_s3::{
    config::{Credentials, Region},
    Client,
};
use bytes::Bytes;
use tracing::{error, info};

use crate::{config::S3Config, error::AppError};

#[derive(Clone)]
pub struct S3Service {
    client: Client,
    bucket_name: String,
    region: String,
    endpoint: Option<String>,
    use_path_style: bool,
}

impl S3Service {
    /// Initialize S3 service with configuration
    pub async fn new(config: S3Config) -> Result<Self, AppError> {
        let mut aws_config_loader = aws_config::defaults(BehaviorVersion::latest())
            .region(Region::new(config.region.clone()));

        // Configure for LocalStack if endpoint is provided
        if let Some(endpoint) = &config.endpoint {
            info!("Using custom S3 endpoint: {}", endpoint);

            // For LocalStack, we need to set dummy credentials if not provided
            let credentials = Credentials::new(
                std::env::var("AWS_ACCESS_KEY_ID").unwrap_or_else(|_| "test".to_string()),
                std::env::var("AWS_SECRET_ACCESS_KEY").unwrap_or_else(|_| "test".to_string()),
                None,
                None,
                "custom",
            );

            aws_config_loader = aws_config_loader.credentials_provider(credentials);
        }

        let sdk_config = aws_config_loader.load().await;

        let mut s3_config_builder = aws_sdk_s3::config::Builder::from(&sdk_config);

        // Apply custom endpoint and path style for LocalStack
        if let Some(endpoint) = &config.endpoint {
            s3_config_builder = s3_config_builder
                .endpoint_url(endpoint)
                .force_path_style(config.use_path_style);
        }

        let s3_config = s3_config_builder.build();
        let client = Client::from_conf(s3_config);

        // Validate ARN if provided
        if let Some(arn) = &config.bucket_arn {
            Self::validate_bucket_arn(&config.bucket_name, arn);
        }

        info!(
            "S3 service initialized: bucket={}, region={}, arn={}",
            config.bucket_name,
            config.region,
            config.bucket_arn.as_deref().unwrap_or("not provided")
        );

        Ok(Self {
            client,
            bucket_name: config.bucket_name.clone(),
            region: config.region.clone(),
            endpoint: config.endpoint.clone(),
            use_path_style: config.use_path_style,
        })
    }

    /// Construct the public URL for an S3 object
    ///
    /// Returns the full HTTPS URL to access the object.
    /// - For AWS S3: https://{bucket}.s3.{region}.amazonaws.com/{key}
    /// - For LocalStack (path-style): {endpoint}/{bucket}/{key}
    pub fn get_object_url(&self, key: &str) -> String {
        if let Some(ref endpoint) = self.endpoint {
            // Custom endpoint (e.g., LocalStack) - use path style
            if self.use_path_style {
                format!("{}/{}/{}", endpoint, self.bucket_name, key)
            } else {
                // Virtual-hosted style for custom endpoint
                format!(
                    "https://{}.{}/{}",
                    self.bucket_name,
                    endpoint
                        .trim_start_matches("https://")
                        .trim_start_matches("http://"),
                    key
                )
            }
        } else {
            // Standard AWS S3 URL format (virtual-hosted style)
            // https://bucket-name.s3.region.amazonaws.com/key
            format!(
                "https://{}.s3.{}.amazonaws.com/{}",
                self.bucket_name, self.region, key
            )
        }
    }

    /// Generate a presigned URL for accessing an S3 object
    ///
    /// Returns a temporary URL that allows access to the object for a limited time (default 1 hour).
    pub async fn get_presigned_url(
        &self,
        key: &str,
        expires_in_secs: u64,
    ) -> Result<String, AppError> {
        use aws_sdk_s3::presigning::PresigningConfig;
        use std::time::Duration;

        info!(
            "Generating presigned URL for key: {} (expires in {} seconds)",
            key, expires_in_secs
        );

        let presigning_config = PresigningConfig::builder()
            .expires_in(Duration::from_secs(expires_in_secs))
            .build()
            .map_err(|e| {
                AppError::InternalError(format!("Failed to build presigning config: {}", e))
            })?;

        let presigned_request = self
            .client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .presigned(presigning_config)
            .await
            .map_err(|e| {
                AppError::InternalError(format!("Failed to generate presigned URL: {}", e))
            })?;

        let url = presigned_request.uri().to_string();
        info!("Generated presigned URL: {}", url);

        Ok(url)
    }

    /// Validate that the ARN matches the bucket name
    ///
    /// ARN format: arn:aws:s3:::bucket-name
    fn validate_bucket_arn(bucket_name: &str, arn: &str) {
        // Parse ARN: arn:aws:s3:::bucket-name
        let parts: Vec<&str> = arn.split(':').collect();

        if parts.len() != 6 {
            tracing::warn!(
                "⚠️  Invalid S3 ARN format: '{}' (expected format: arn:aws:s3:::bucket-name)",
                arn
            );
            return;
        }

        let arn_bucket_name = parts[5];

        if arn_bucket_name != bucket_name {
            tracing::warn!(
                "⚠️  S3 ARN bucket name mismatch! ARN says '{}', but S3_BUCKET_NAME is '{}'",
                arn_bucket_name,
                bucket_name
            );
        } else {
            info!("✅ S3 ARN validated: {} matches bucket name", arn);
        }
    }

    /// Upload a file to S3 asynchronously
    pub async fn upload_file(
        &self,
        key: &str,
        data: Bytes,
        content_type: &str,
    ) -> Result<(), AppError> {
        info!("Uploading file to S3: {}/{}", self.bucket_name, key);

        self.client
            .put_object()
            .bucket(&self.bucket_name)
            .key(key)
            .body(data.into())
            .content_type(content_type)
            .send()
            .await
            .map_err(|e| {
                error!("Failed to upload to S3: {}", e);
                AppError::S3Error(format!("Upload failed: {}", e))
            })?;

        info!("Successfully uploaded file to S3: {}", key);
        Ok(())
    }

    /// Download a file from S3
    pub async fn download_file(&self, key: &str) -> Result<Vec<u8>, AppError> {
        info!("Downloading file from S3: {}/{}", self.bucket_name, key);

        let response = self
            .client
            .get_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .map_err(|e| {
                error!("Failed to download from S3: {}", e);
                AppError::S3Error(format!("Download failed: {}", e))
            })?;

        let bytes = response
            .body
            .collect()
            .await
            .map_err(|e| {
                error!("Failed to read S3 response body: {}", e);
                AppError::S3Error(format!("Failed to read response body: {}", e))
            })?
            .into_bytes();

        info!(
            "Successfully downloaded {} bytes from S3: {}",
            bytes.len(),
            key
        );

        Ok(bytes.to_vec())
    }

    /// Check if bucket exists (useful for health checks)
    pub async fn check_bucket_exists(&self) -> Result<bool, AppError> {
        match self
            .client
            .head_bucket()
            .bucket(&self.bucket_name)
            .send()
            .await
        {
            Ok(_) => Ok(true),
            Err(e) => {
                error!("Bucket check failed: {}", e);
                Ok(false)
            }
        }
    }

    /// Delete an object from S3
    pub async fn delete_object(&self, key: &str) -> Result<(), AppError> {
        info!("Deleting object from S3: {}/{}", self.bucket_name, key);

        self.client
            .delete_object()
            .bucket(&self.bucket_name)
            .key(key)
            .send()
            .await
            .map_err(|e| {
                error!("Failed to delete from S3: {}", e);
                AppError::S3Error(format!("Delete failed: {}", e))
            })?;

        info!("Successfully deleted object from S3: {}", key);
        Ok(())
    }
}
