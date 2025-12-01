use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Handle for a spawned background processing task
#[allow(dead_code)]
pub struct TaskHandle {
    /// The tokio task handle
    pub handle: JoinHandle<()>,
    /// Cancellation token to signal task should stop
    pub cancel_token: CancellationToken,
    /// Document ID this task is processing
    pub document_id: Uuid,
    /// When this task was started
    pub started_at: chrono::DateTime<chrono::Utc>,
}

/// Registry to track and manage active background processing tasks
///
/// This registry allows us to:
/// - Track which documents are currently being processed
/// - Cancel in-flight processing tasks when requested
/// - Automatically clean up task handles when processing completes
#[derive(Clone)]
pub struct TaskRegistry {
    tasks: Arc<RwLock<HashMap<Uuid, TaskHandle>>>,
}

impl TaskRegistry {
    /// Create a new empty task registry
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Register a new task for tracking
    ///
    /// This should be called immediately after spawning a background task
    /// to enable cancellation support.
    #[allow(dead_code)]
    pub async fn register(
        &self,
        document_id: Uuid,
        handle: JoinHandle<()>,
        cancel_token: CancellationToken,
    ) {
        let mut tasks = self.tasks.write().await;
        tasks.insert(
            document_id,
            TaskHandle {
                handle,
                cancel_token,
                document_id,
                started_at: chrono::Utc::now(),
            },
        );
        tracing::info!("Registered task for document {}", document_id);
    }

    /// Unregister a task when processing completes
    ///
    /// This should be called when a task finishes (successfully or with error).
    /// Use scopeguard to ensure this is always called even on early returns or panics.
    #[allow(dead_code)]
    pub async fn unregister(&self, document_id: &Uuid) {
        let mut tasks = self.tasks.write().await;
        if tasks.remove(document_id).is_some() {
            tracing::info!("Unregistered task for document {}", document_id);
        }
    }

    /// Request cancellation of a task
    ///
    /// This signals the task to stop processing via its CancellationToken.
    /// Returns true if an active task was found and signaled, false otherwise.
    ///
    /// Note: This is a graceful cancellation request, not a forced abort.
    /// The task must check the cancellation token and exit cooperatively.
    pub async fn cancel(&self, document_id: &Uuid) -> bool {
        let tasks = self.tasks.read().await;
        if let Some(task_handle) = tasks.get(document_id) {
            tracing::info!("Requesting cancellation for document {}", document_id);
            task_handle.cancel_token.cancel();
            true
        } else {
            tracing::debug!("No active task found for document {}", document_id);
            false
        }
    }

    /// Check if a document has an active processing task
    #[allow(dead_code)]
    pub async fn has_active_task(&self, document_id: &Uuid) -> bool {
        let tasks = self.tasks.read().await;
        tasks.contains_key(document_id)
    }

    /// Get the number of currently active tasks
    ///
    /// Useful for monitoring and metrics.
    #[allow(dead_code)]
    pub async fn active_count(&self) -> usize {
        let tasks = self.tasks.read().await;
        tasks.len()
    }
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_register_and_unregister() {
        let registry = TaskRegistry::new();
        let doc_id = Uuid::new_v4();
        let cancel_token = CancellationToken::new();
        let handle = tokio::spawn(async {});

        registry
            .register(doc_id, handle, cancel_token.clone())
            .await;
        assert!(registry.has_active_task(&doc_id).await);
        assert_eq!(registry.active_count().await, 1);

        registry.unregister(&doc_id).await;
        assert!(!registry.has_active_task(&doc_id).await);
        assert_eq!(registry.active_count().await, 0);
    }

    #[tokio::test]
    async fn test_cancel_nonexistent() {
        let registry = TaskRegistry::new();
        let cancelled = registry.cancel(&Uuid::new_v4()).await;
        assert!(!cancelled);
    }

    #[tokio::test]
    async fn test_cancellation_signal() {
        let registry = TaskRegistry::new();
        let doc_id = Uuid::new_v4();
        let cancel_token = CancellationToken::new();
        let token_clone = cancel_token.clone();

        let handle = tokio::spawn(async move {
            token_clone.cancelled().await;
        });

        registry
            .register(doc_id, handle, cancel_token.clone())
            .await;

        let cancelled = registry.cancel(&doc_id).await;
        assert!(cancelled);

        // Give the task a moment to process cancellation
        tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
    }

    #[tokio::test]
    async fn test_multiple_tasks() {
        let registry = TaskRegistry::new();
        let doc_id1 = Uuid::new_v4();
        let doc_id2 = Uuid::new_v4();

        let cancel_token1 = CancellationToken::new();
        let cancel_token2 = CancellationToken::new();

        let handle1 = tokio::spawn(async {});
        let handle2 = tokio::spawn(async {});

        registry.register(doc_id1, handle1, cancel_token1).await;
        registry.register(doc_id2, handle2, cancel_token2).await;

        assert_eq!(registry.active_count().await, 2);
        assert!(registry.has_active_task(&doc_id1).await);
        assert!(registry.has_active_task(&doc_id2).await);

        registry.unregister(&doc_id1).await;
        assert_eq!(registry.active_count().await, 1);
        assert!(!registry.has_active_task(&doc_id1).await);
        assert!(registry.has_active_task(&doc_id2).await);
    }
}
