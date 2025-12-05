#![allow(dead_code)]

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Detailed progress information for document processing
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProcessingProgress {
    /// Overall progress percentage (0-100)
    pub progress_percentage: u8,

    /// Current step being executed
    pub current_step: String,

    /// Detailed description of current operation
    pub current_operation: Option<String>,

    /// Total number of major steps in the pipeline
    pub total_steps: u8,

    /// Number of steps completed
    pub completed_steps: u8,

    /// List of completed steps with timestamps
    pub step_history: Vec<ProcessingStep>,

    /// Whether the document is currently being processed
    pub is_processing: bool,

    /// Estimated time remaining in seconds (optional)
    pub estimated_seconds_remaining: Option<u32>,

    /// Last update timestamp
    pub last_updated: DateTime<Utc>,
}

/// Individual processing step with timing information
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProcessingStep {
    /// Step name
    pub step: String,

    /// Step description
    pub description: String,

    /// When this step started
    pub started_at: DateTime<Utc>,

    /// When this step completed (if finished)
    pub completed_at: Option<DateTime<Utc>>,

    /// Duration in seconds (if completed)
    pub duration_seconds: Option<f64>,

    /// Whether this step succeeded
    pub success: bool,

    /// Error message if step failed
    pub error: Option<String>,
}

impl ProcessingProgress {
    /// Create initial progress for a newly uploaded document
    pub fn new() -> Self {
        Self {
            progress_percentage: 0,
            current_step: "Uploaded".to_string(),
            current_operation: Some("Document uploaded, queued for processing".to_string()),
            total_steps: 8, // Upload, OCR, Preprocessing, Extraction, Validation, Deal Extraction, Embedding, Complete
            completed_steps: 0,
            step_history: vec![],
            is_processing: false,
            estimated_seconds_remaining: None,
            last_updated: Utc::now(),
        }
    }

    /// Start a new step
    pub fn start_step(&mut self, step: String, description: String) {
        self.current_step = step.clone();
        self.current_operation = Some(description.clone());
        self.is_processing = true;
        self.last_updated = Utc::now();

        self.step_history.push(ProcessingStep {
            step,
            description,
            started_at: Utc::now(),
            completed_at: None,
            duration_seconds: None,
            success: false,
            error: None,
        });

        self.update_percentage();
    }

    /// Complete the current step
    pub fn complete_step(&mut self, success: bool, error: Option<String>) {
        if let Some(last_step) = self.step_history.last_mut() {
            last_step.completed_at = Some(Utc::now());
            last_step.duration_seconds = Some(
                (Utc::now() - last_step.started_at)
                    .num_milliseconds() as f64
                    / 1000.0,
            );
            last_step.success = success;
            last_step.error = error;
        }

        if success {
            self.completed_steps += 1;
        }

        self.update_percentage();
        self.last_updated = Utc::now();
    }

    /// Update the current operation description
    pub fn update_operation(&mut self, operation: String) {
        self.current_operation = Some(operation);
        self.last_updated = Utc::now();
    }

    /// Mark processing as complete
    pub fn mark_complete(&mut self) {
        self.progress_percentage = 100;
        self.completed_steps = self.total_steps;
        self.is_processing = false;
        self.current_step = "Complete".to_string();
        self.current_operation = Some("Processing completed successfully".to_string());
        self.estimated_seconds_remaining = Some(0);
        self.last_updated = Utc::now();
    }

    /// Mark processing as failed
    pub fn mark_failed(&mut self, error: String) {
        self.is_processing = false;
        self.current_step = "Failed".to_string();
        self.current_operation = Some(error);
        self.estimated_seconds_remaining = Some(0);
        self.last_updated = Utc::now();
    }

    /// Update progress percentage based on completed steps
    fn update_percentage(&mut self) {
        if self.total_steps > 0 {
            // Calculate percentage with a small buffer for partial completion of current step
            let base_percentage = (self.completed_steps as f64 / self.total_steps as f64) * 100.0;

            // Add partial progress for current step (assume 50% through current step)
            let partial_step = if self.completed_steps < self.total_steps && self.is_processing {
                (1.0 / self.total_steps as f64) * 50.0 // 50% of next step
            } else {
                0.0
            };

            let new_percentage = ((base_percentage + partial_step).min(99.0)) as u8;

            // IMPORTANT: Never let progress go backwards
            // This prevents issues when manual progress updates are higher than calculated values
            if new_percentage > self.progress_percentage {
                self.progress_percentage = new_percentage;
            }
        }
    }

    /// Estimate remaining time based on average step duration
    pub fn estimate_remaining_time(&mut self) {
        let completed_with_time: Vec<_> = self
            .step_history
            .iter()
            .filter(|s| s.duration_seconds.is_some())
            .collect();

        if !completed_with_time.is_empty() {
            let avg_duration: f64 = completed_with_time
                .iter()
                .map(|s| s.duration_seconds.unwrap())
                .sum::<f64>()
                / completed_with_time.len() as f64;

            let remaining_steps = self.total_steps.saturating_sub(self.completed_steps);
            self.estimated_seconds_remaining = Some((avg_duration * remaining_steps as f64) as u32);
        }
    }
}

impl Default for ProcessingProgress {
    fn default() -> Self {
        Self::new()
    }
}
