use axum::{
    extract::{Path, State},
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{error, info};
use uuid::Uuid;

use crate::{
    error::AppError, services::openrouter::ChatMessage, state::AppState, utils::truncate_safe,
};

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub document_id: String,
    pub message: String,
    #[serde(default)]
    pub conversation_history: Vec<ChatMessage>,
}

#[derive(Debug, Serialize)]
pub struct ChatResponse {
    pub response: String,
    pub sources: Vec<SourceInfo>,
    pub usage: Option<TokenUsage>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SourceInfo {
    pub chunk_id: String,
    pub chunk_text: String,
    pub similarity_score: f64,
    pub chunk_index: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TokenUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

/// Handle chat requests about a document
///
/// Uses semantic search to find relevant chunks and structured data,
/// then sends to OpenRouter for AI inference.
pub async fn chat_with_document(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ChatRequest>,
) -> Result<Json<ChatResponse>, AppError> {
    info!(
        "Chat request for document {}: {}",
        request.document_id, request.message
    );

    // Parse document_id as UUID
    let document_uuid = Uuid::parse_str(&request.document_id).map_err(|e| {
        error!("Invalid document ID format: {}", e);
        AppError::ValidationError(format!("Invalid document ID: {}", e))
    })?;

    // Perform semantic search to find relevant chunks
    let search_results = state
        .semantic_search
        .search(&request.document_id, &request.message, 5)
        .await
        .map_err(|e| {
            error!("Semantic search failed: {}", e);
            AppError::InternalError(format!("Semantic search failed: {}", e))
        })?;

    // Verify the document exists (we rely on semantic search for content)
    let _document = state
        .document_db
        .get_document(&document_uuid)
        .await
        .map_err(|e| {
            error!("Failed to fetch document: {}", e);
            AppError::InternalError(format!("Failed to fetch document: {}", e))
        })?
        .ok_or_else(|| AppError::NotFound("Document not found".to_string()))?;

    // Build context from search results and structured data
    let mut context = String::new();

    // Add semantic search results
    if !search_results.is_empty() {
        context.push_str("## Relevant Document Sections:\n\n");
        for (idx, result) in search_results.iter().enumerate() {
            context.push_str(&format!(
                "### Section {} (similarity: {:.2}):\n{}\n\n",
                idx + 1,
                result.similarity_score,
                result.chunk_text
            ));
        }
    }

    // Note: We don't include full extraction_results here as they can be massive for large documents
    // The semantic search results above already provide the most relevant context
    // If you need structured data, query specific sections or use the /extraction endpoint

    // Build the prompt for OpenRouter
    let system_message = format!(
        "You are a helpful assistant analyzing a document. \
        You have access to relevant sections from the document retrieved through semantic search. \
        Answer the user's question based on the provided context. \
        If you cannot find the answer in the context, say so clearly.\n\n\
        Context:\n{}",
        context
    );

    // Build message history
    let mut messages = vec![ChatMessage {
        role: "system".to_string(),
        content: system_message,
    }];

    // Add conversation history
    for msg in request.conversation_history {
        messages.push(msg);
    }

    // Add current user message
    messages.push(ChatMessage {
        role: "user".to_string(),
        content: request.message.clone(),
    });

    // Call OpenRouter for AI inference
    let completion = state
        .openrouter
        .chat_completion(messages, Some(0.7), Some(2000))
        .await
        .map_err(|e| {
            error!("OpenRouter request failed: {}", e);
            AppError::ExternalApiError(format!("AI inference failed: {}", e))
        })?;

    // Build response with sources
    let sources: Vec<SourceInfo> = search_results
        .iter()
        .map(|r| SourceInfo {
            chunk_id: r.id.clone(),
            chunk_text: r.chunk_text.clone(),
            similarity_score: r.similarity_score,
            chunk_index: r.chunk_index,
        })
        .collect();

    let usage = completion.usage.map(|u| TokenUsage {
        prompt_tokens: u.prompt_tokens,
        completion_tokens: u.completion_tokens,
        total_tokens: u.total_tokens,
    });

    info!(
        "Chat response generated for document {}, {} sources used",
        request.document_id,
        sources.len()
    );

    Ok(Json(ChatResponse {
        response: completion.message,
        sources,
        usage,
    }))
}

/// Generate priority tasks from a document
///
/// Analyzes the document using AI to generate actionable high-priority tasks.
pub async fn generate_priority_tasks(
    State(state): State<Arc<AppState>>,
    Path(document_id): Path<String>,
) -> Result<Json<TaskGenerationResponse>, AppError> {
    info!("Generating priority tasks for document {}", document_id);

    // Parse document_id as UUID
    let document_uuid = Uuid::parse_str(&document_id).map_err(|e| {
        error!("Invalid document ID format: {}", e);
        AppError::ValidationError(format!("Invalid document ID: {}", e))
    })?;

    // Get the document
    let document = state
        .document_db
        .get_document(&document_uuid)
        .await
        .map_err(|e| {
            error!("Failed to fetch document: {}", e);
            AppError::InternalError(format!("Failed to fetch document: {}", e))
        })?
        .ok_or_else(|| AppError::NotFound("Document not found".to_string()))?;

    // Build context from OCR text and structured data
    let mut context = String::new();

    if let Some(ocr_text) = &document.ocr_text {
        context.push_str("## Document Overview:\n\n");
        // Limit to first 5000 characters to stay well within token limits
        // This provides enough context for task generation without overwhelming the model
        let truncated_text = if ocr_text.len() > 5000 {
            let truncated = truncate_safe(ocr_text, 5000);
            format!(
                "{}...\n\n[Document truncated - total length: {} characters]",
                truncated,
                ocr_text.len()
            )
        } else {
            ocr_text.to_string()
        };
        context.push_str(&truncated_text);
        context.push_str("\n\n");
    }

    // Note: Extraction results excluded to avoid token limits for large documents
    // Task generation works best with document overview rather than detailed structured data

    // Create prompt for task generation
    let prompt = format!(
        "{}\n\n\
        Based on the above document, generate a list of 5-7 high-priority actionable tasks. \
        These should be specific, concrete actions that someone would need to take \
        related to this document. For each task, provide:\n\
        - A clear, concise title\n\
        - A brief description of what needs to be done\n\
        - Priority level (high, medium, or low)\n\
        - Category (e.g., review, compliance, financial, legal, operational)\n\n\
        Format your response as a JSON array of objects with fields: title, description, priority, category",
        context
    );

    // Call OpenRouter
    let response = state
        .openrouter
        .simple_completion(
            "You are a helpful assistant that analyzes legal and financial documents \
            to generate actionable priority tasks. Always respond with valid JSON.",
            &prompt,
        )
        .await
        .map_err(|e| {
            error!("OpenRouter request failed: {}", e);
            AppError::ExternalApiError(format!("AI task generation failed: {}", e))
        })?;

    // Try to parse the response as JSON
    // First, try to extract JSON from the response if it's wrapped in markdown
    let json_str = if response.contains("```json") {
        response
            .split("```json")
            .nth(1)
            .and_then(|s| s.split("```").next())
            .unwrap_or(&response)
            .trim()
    } else if response.contains("```") {
        response
            .split("```")
            .nth(1)
            .and_then(|s| s.split("```").next())
            .unwrap_or(&response)
            .trim()
    } else {
        response.trim()
    };

    // Parse the JSON - the AI returns {"tasks": [...]}
    #[derive(Deserialize)]
    struct AiTaskResponse {
        tasks: Vec<PriorityTask>,
    }

    let tasks: Vec<PriorityTask> =
        if let Ok(task_wrapper) = serde_json::from_str::<AiTaskResponse>(json_str) {
            // Response is {"tasks": [...]}
            info!(
                "Successfully parsed task response with {} tasks",
                task_wrapper.tasks.len()
            );
            task_wrapper.tasks
        } else if let Ok(tasks_array) = serde_json::from_str::<Vec<PriorityTask>>(json_str) {
            // Response is [...]
            info!(
                "Successfully parsed task array with {} tasks",
                tasks_array.len()
            );
            tasks_array
        } else {
            error!("Failed to parse task generation response as JSON");
            error!("Response was: {}", response);
            return Err(AppError::InternalError(
                "Failed to parse AI response".to_string(),
            ));
        };

    info!(
        "Generated {} priority tasks for document {}",
        tasks.len(),
        document_id
    );

    Ok(Json(TaskGenerationResponse { document_id, tasks }))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TaskGenerationResponse {
    pub document_id: String,
    pub tasks: Vec<PriorityTask>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PriorityTask {
    pub title: String,
    pub description: String,
    pub priority: String,
    pub category: String,
}

/// Get extraction results for a document
pub async fn get_extraction(
    State(state): State<Arc<AppState>>,
    Path(document_id): Path<String>,
) -> Result<Json<ExtractionResponse>, AppError> {
    info!("Fetching extraction results for document {}", document_id);

    // Parse document_id as UUID
    let document_uuid = Uuid::parse_str(&document_id).map_err(|e| {
        error!("Invalid document ID format: {}", e);
        AppError::ValidationError(format!("Invalid document ID: {}", e))
    })?;

    let document = state
        .document_db
        .get_document(&document_uuid)
        .await
        .map_err(|e| {
            error!("Failed to fetch document: {}", e);
            AppError::InternalError(format!("Failed to fetch document: {}", e))
        })?
        .ok_or_else(|| AppError::NotFound("Document not found".to_string()))?;

    // Try to infer document type from extraction results
    let document_type = document.extraction_results.as_ref().and_then(|results| {
        results.first().and_then(|result| {
            // Access document type from the extraction JSON
            result
                .extraction
                .get("doc_type")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
    });

    Ok(Json(ExtractionResponse {
        document_id,
        extraction_results: document.extraction_results,
        document_type,
    }))
}

#[derive(Debug, Serialize)]
pub struct ExtractionResponse {
    pub document_id: String,
    pub extraction_results: Option<Vec<crate::models::extraction::ExtractionResult>>,
    pub document_type: Option<String>,
}

/// Get all embedding chunks for a document
pub async fn get_embeddings(
    State(state): State<Arc<AppState>>,
    Path(document_id): Path<String>,
) -> Result<Json<EmbeddingsResponse>, AppError> {
    info!("Fetching embeddings for document {}", document_id);

    let chunks = state
        .semantic_search
        .get_all_chunks(&document_id)
        .await
        .map_err(|e| {
            error!("Failed to fetch embeddings: {}", e);
            AppError::InternalError(format!("Failed to fetch embeddings: {}", e))
        })?;

    Ok(Json(EmbeddingsResponse {
        document_id,
        chunks: chunks
            .into_iter()
            .map(|c| EmbeddingChunkInfo {
                chunk_index: c.chunk_index,
                chunk_text: c.chunk_text,
                char_count: c.metadata.char_count,
            })
            .collect(),
    }))
}

#[derive(Debug, Serialize)]
pub struct EmbeddingsResponse {
    pub document_id: String,
    pub chunks: Vec<EmbeddingChunkInfo>,
}

#[derive(Debug, Serialize)]
pub struct EmbeddingChunkInfo {
    pub chunk_index: usize,
    pub chunk_text: String,
    pub char_count: usize,
}
