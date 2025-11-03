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

#### 2. OCR Processing: DeepSeek OCR Model
- **Location**: Hosted on Modal
- **Purpose**: Extract text content from uploaded documents
- **Output**: Raw text with metadata about document structure
- **Integration**: Stream documents to Modal endpoint, receive OCR results

#### 3. Text Processing Service
- **Location**: Internal service (Rust)
- **Purpose**: Break OCR text into logical sections
- **Logic**: Identify document sections (headers, paragraphs, tables, etc.)
- **Output**: Structured sections ready for extraction

#### 4. Extract Model
- **Location**: Hosted on Modal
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
- **Location**: Hosted on Modal
- **Purpose**: Generate vector embeddings for semantic search
- **Input**: OCR text output
- **Output**: High-dimensional vector embeddings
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

### Why Modal?
- Hosts ML models (OCR, Extract, Embeddings) with serverless infrastructure
- Scalable and cost-effective for AI workloads
- Reduces operational overhead for model serving

### Why SurrealDB?
- Multi-model database supporting both vector and relational data
- Native support for vector embeddings (semantic search)
- Can store metadata and structured data alongside vectors

### Why OpenRouter?
- Unified API for accessing multiple AI models
- Enables flexible AI inference without vendor lock-in

## External Service Integration

### Modal Services
The pipeline interacts with three Modal-hosted models:

1. **DeepSeek OCR Model**
   - Endpoint: TBD
   - Authentication: Modal API token
   - Input format: Document stream
   - Output format: JSON with text and metadata

2. **Extract Model**
   - Endpoint: TBD
   - Authentication: Modal API token
   - Input format: Text sections
   - Output format: BAML-structured JSON

3. **Text Embedding Model**
   - Endpoint: TBD
   - Authentication: Modal API token
   - Input format: Text string
   - Output format: Vector array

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
- Modal client for OCR, Extract, Embedding models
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

## Important Notes

1. **Parallel Processing**: OCR result feeds two parallel paths (extraction and embedding)
2. **BAML Format**: Structured JSON format used by ARDA taxonomy (implementation details in ARDA Credit Server)
3. **Modal Models**: All three ML models are hosted on Modal and accessed via API
4. **Error Resilience**: Pipeline must handle failures gracefully (model timeouts, API errors, etc.)
5. **Streaming**: Consider streaming large documents to avoid memory issues

## Related Resources

- ARDA Credit Server repository: [Link TBD]
- Modal documentation: https://modal.com/docs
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
