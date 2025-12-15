# ARDA Ingestion Pipeline - Claude Code Context

This document provides detailed context about the ARDA Ingestion Pipeline for Claude Code to assist with development, debugging, and feature implementation.

## Project Purpose

The ARDA Ingestion Pipeline is a critical backend service that processes document uploads through a multi-stage AI pipeline. It orchestrates OCR processing, structured data extraction, embedding generation, and storage across multiple services to enable document analysis and semantic search capabilities.

## Detailed Architecture

### System Components

#### 1. Entry Point: Document Upload
- Accepts document uploads from users (likely via HTTP/REST API)
- Triggers the entire ingestion pipeline
- Documents can be in various formats (PDF, images, etc.)

#### 2. OCR Processing: PaddleOCR-VL
- **Location**: DeepInfra (accessed via Cloudflare AI Gateway)
- **Model**: PaddlePaddle/PaddleOCR-VL-0.9B (900M parameters)
- **Context Window**: 16,384 tokens
- **Purpose**: Extract text content from uploaded documents
- **Output**: Raw text with metadata about document structure
- **Integration**: OpenAI-compatible vision API with base64-encoded images

#### 3. Text Processing Service
- **Location**: Internal service (Rust)
- **Purpose**: Break OCR text into logical sections
- **Logic**: Identify document sections (headers, paragraphs, tables, etc.)
- **Output**: Structured sections ready for extraction

#### 4. Extract Model: NuExtract
- **Location**: NuExtract Direct API
- **Purpose**: Transform text sections into structured ARDA taxonomy data
- **Input**: Individual document sections
- **Output**: Structured data conforming to ARDA taxonomy in BAML format
- **Note**: BAML is a structured JSON format (no need to explain format details)

#### 5. ARDA Credit Server Integration
- **Location**: External service with REST APIs
- **Purpose**: Insert structured ARDA taxonomy data into the database
- **Integration Point**: Receives BAML-formatted data from Extract Model
- **Database**: Writes to SurrealDB

#### 6. Text Embedding Model
- **Location**: DeepInfra (accessed via Cloudflare AI Gateway)
- **Model**: Qwen/Qwen3-Embedding-8B (4096 dimensions)
- **Purpose**: Generate vector embeddings for semantic search
- **Input**: OCR text output
- **Output**: High-dimensional vector embeddings (4096-d)
- **Use Case**: Enable similarity search and semantic queries

#### 7. SurrealDB Storage
Three types of data stored:
- **Vector Embeddings**: For semantic search capabilities
- **Document Metadata**: Text and metadata (non-vector storage)
- **Structured BAML**: ARDA taxonomy structured data (via ARDA Credit Server)

#### 8. OpenRouter Integration
- **Purpose**: AI inference using vector embeddings
- **Input**: Stored embeddings from SurrealDB
- **Use Case**: Answer queries, generate insights from document data

### Data Flow Summary

```
Document → OCR → [Fork]
                   ├→ Sections → Extract → ARDA Credit APIs → SurrealDB (BAML)
                   └→ Embeddings → SurrealDB (vectors + metadata) → OpenRouter (inference)
```

## Technology Choices

### Why Rust?
- Rust is the standard backend programming language across the ARDA stack
- Provides memory safety, performance, and concurrency benefits
- Ideal for high-throughput document processing pipelines

### Why Cloudflare AI Gateway + DeepInfra?
- Unified proxy for multiple AI providers with BYOK (Bring Your Own Key)
- Caching and rate limiting at the gateway level
- Cloudflare AI Gateway provides observability and cost tracking
- DeepInfra offers competitive pricing and model selection
- OpenAI-compatible API for easy integration

### Why SurrealDB?
- Multi-model database supporting both vector and relational data
- Native support for vector embeddings (semantic search)
- Can store metadata and structured data alongside vectors

### Why OpenRouter?
- Unified API for accessing multiple AI models
- Enables flexible AI inference without vendor lock-in

## External Service Integration

### AI Service Integrations

1. **PaddleOCR-VL (via Cloudflare AI Gateway + DeepInfra)**
   - Endpoint: `https://gateway.ai.cloudflare.com/v1/{account_id}/{gateway_id}/compat/chat/completions`
   - Model: `custom-deepinfra/PaddlePaddle/PaddleOCR-VL-0.9B`
   - Authentication: DeepInfra API key + Cloudflare Gateway token
   - Input format: OpenAI vision API (base64-encoded images)
   - Output format: Chat completion with extracted text
   - Max tokens: 16,384

2. **NuExtract Direct API**
   - Endpoint: `https://nuextract.ai/api`
   - Authentication: NuExtract API key + Project ID
   - Input format: Text sections with schema
   - Output format: BAML-structured JSON

3. **Text Embeddings (via Cloudflare AI Gateway + DeepInfra)**
   - Endpoint: `https://gateway.ai.cloudflare.com/v1/{account_id}/{gateway_id}/embeddings`
   - Model: `Qwen/Qwen3-Embedding-8B`
   - Authentication: DeepInfra API key + Cloudflare Gateway token
   - Input format: Text string
   - Output format: Vector array (4096 dimensions)

### ARDA Credit Server APIs
- Base URL: Configured via environment variable
- Authentication: API key
- Key endpoints: TBD (document these as they're discovered)
- Purpose: Insert ARDA taxonomy structured data into SurrealDB

### OpenRouter API
- Base URL: https://openrouter.ai/api/v1
- Authentication: Bearer token
- Purpose: AI inference using stored embeddings

## Database Strategy

### SurrealDB Schema (To Be Defined)

Expected collections/tables:
- `documents`: Document metadata (upload info, processing status)
- `embeddings`: Vector embeddings with document references
- `sections`: Document sections with extracted text
- `arda_taxonomy`: Structured BAML data (managed by ARDA Credit Server)

## Implementation Roadmap

### Phase 1: Core Infrastructure
- Set up Rust project structure
- Configure environment and dependencies
- Implement basic HTTP server

### Phase 2: Service Integrations
- Cloudflare AI Gateway client for OCR and embeddings (DeepInfra)
- NuExtract Direct API client for extraction
- ARDA Credit Server API client
- SurrealDB connection and operations
- OpenRouter client

### Phase 3: Pipeline Orchestration
- Document upload handler
- OCR processing workflow
- Section extraction and processing
- Parallel execution of embedding and extraction pipelines

### Phase 4: Data Storage
- SurrealDB schema design
- Vector storage implementation
- Metadata storage
- Integration with ARDA Credit Server for BAML data

### Phase 5: Error Handling & Monitoring
- Retry logic for external services
- Error logging and tracking
- Performance monitoring
- Pipeline status tracking

## Development Conventions

### Code Organization
- Use modules to separate concerns (handlers, services, clients, models)
- Follow Rust naming conventions and idioms
- Implement proper error handling with custom error types
- Use async/await for I/O operations

### Error Handling
- Define custom error types for each module
- Use `Result<T, E>` for fallible operations
- Implement proper error context with `anyhow` or custom types
- Log errors with appropriate severity levels

### Testing Strategy
- Unit tests for business logic
- Integration tests for external service clients
- Mock external services in tests
- Test error handling and edge cases

### Configuration Management
- Use environment variables for all external service configuration
- Provide sensible defaults where possible
- Document all required environment variables
- Use `.env.example` as template

### Unicode Handling

**CRITICAL RULE: Never Use Direct String Slicing for Truncation**

Rust's string slicing operator `[..]` works on **byte indices**, not character boundaries. Multi-byte UTF-8 characters (Chinese, Japanese, Korean, emoji, etc.) can span 1-4 bytes, and slicing in the middle of a character causes a panic.

This is particularly important for the ARDA pipeline as documents often contain:
- CJK (Chinese, Japanese, Korean) characters in party names, addresses, and definitions
- Currency symbols (¥, €, £)
- Mathematical symbols
- Emoji in modern documents

#### ❌ NEVER DO THIS:
```rust
let preview = &text[..200];  // PANIC if byte 200 is mid-character
let truncated = &text[..n];  // UNSAFE for any multi-byte text
```

#### ✅ ALWAYS DO THIS:
```rust
use crate::utils::{truncate_safe, format_for_log};

// For string slices (no allocation)
let preview = truncate_safe(text, 200);

// For logging with ellipsis (String allocation)
let log_msg = format_for_log(text, 200);
```

#### Available Utility Functions

The `utils` module provides two safe truncation functions:

1. **`truncate_safe(s: &str, max_bytes: usize) -> &str`**
   - Returns a string slice truncated at a character boundary
   - Zero allocations
   - Guaranteed to never panic on valid UTF-8

2. **`format_for_log(s: &str, max_bytes: usize) -> String`**
   - Returns a String with "..." appended if truncated
   - Convenient for logging
   - Always safe with multi-byte characters

#### Why This Matters

A production bug (December 2024) caused extraction to crash on documents with Chinese characters because of unsafe slicing in logging code. Documents would get stuck in "extracting" status indefinitely because the process panicked before updating the status to "complete" or "failed".

**All unsafe slicing has been fixed** as of the Unicode safety patch, but future code must follow these guidelines to prevent regressions.

## Important Notes

1. **Parallel Processing**: OCR result feeds two parallel paths (extraction and embedding)
2. **BAML Format**: Structured JSON format used by ARDA taxonomy (implementation details in ARDA Credit Server)
3. **Cloudflare AI Gateway**: Uses BYOK (Bring Your Own Key) pattern with `custom-deepinfra/` prefix
4. **Concurrency Control**: Semaphore-based rate limiting for OCR and extraction APIs
5. **Server-Side Throttling**: DeepInfra processes ~1-1.5 pages/second regardless of client concurrency
6. **Error Resilience**: Pipeline must handle failures gracefully (model timeouts, API errors, etc.)
7. **PDF Processing**: Uses pdf2image crate (wraps pdftoppm) for PDF rasterization at 150 DPI

## Related Resources

- ARDA Credit Server repository: [Link TBD]
- Cloudflare AI Gateway documentation: https://developers.cloudflare.com/ai-gateway/
- DeepInfra documentation: https://deepinfra.com/docs
- NuExtract documentation: https://nuextract.ai/docs
- SurrealDB documentation: https://surrealdb.com/docs
- OpenRouter documentation: https://openrouter.ai/docs
- BAML documentation: [Link TBD]

## Future Enhancements

- Batch processing support
- Webhook notifications for pipeline completion
- Progress tracking for long-running documents
- Document processing queue with priority handling
- Caching for frequently accessed embeddings
- Multi-tenant support

---

**Last Updated**: 2025-11-03
**Project Status**: Initial setup and documentation phase
