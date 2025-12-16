use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// Handle for a spawned background processing task
pub struct TaskHandle {
    /// Cancellation token to signal task should stop
    pub cancel_token: CancellationToken,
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
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::new()
    }
}
