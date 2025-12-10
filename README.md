# ARDA Ingestion Pipeline

A high-performance document ingestion and AI analysis pipeline built in Rust. This service processes uploaded documents through OCR, extracts structured data following the ARDA taxonomy, generates embeddings for semantic search, and stores results in SurrealDB.

## Architecture Overview

```
Document Upload
    ↓
PaddleOCR-VL (Cloudflare AI Gateway + DeepInfra)
    ↓ [OCR text result + metadata]
    ├→ Text Processing Service
    │   ↓ [Split by sections]
    │   └→ NuExtract Direct API
    │       ↓ [ARDA taxonomy structured data]
    │       └→ ARDA Credit Server APIs
    │           ↓
    │           └→ SurrealDB (structured BAML JSON)
    │
    └→ Embeddings (Cloudflare AI Gateway + DeepInfra)
        ↓ [Vector embeddings]
        └→ SurrealDB (vector storage + metadata)
            ↓
            └→ OpenRouter (AI inference)
```

For a detailed visual diagram, see the architecture screenshot in the docs.

## Pipeline Flow

### 1. Document Upload
When a user uploads a document, the pipeline is triggered to process it through multiple stages.

### 2. OCR Processing
- Documents are processed through **PaddleOCR-VL** via Cloudflare AI Gateway (DeepInfra)
- Returns extracted text and metadata from the document
- 16,384 token context window for large documents

### 3. Structured Data Extraction
- OCR text is broken down by sections
- Each section is processed by **NuExtract Direct API**
- Returns structured data following the ARDA taxonomy
- Structured output formatted as BAML JSON
- Data is inserted into the database via **ARDA Credit Server APIs**

### 4. Embedding Generation
- OCR text is sent to **embedding models** via Cloudflare AI Gateway (DeepInfra)
- Generates vector embeddings for semantic search
- Embeddings stored in SurrealDB vector database

### 5. Data Storage
All results are stored in **SurrealDB**:
- Vector embeddings (for semantic search)
- Document metadata (non-vector storage)
- Structured BAML JSON (via ARDA Credit Server)

### 6. AI Inference
- Vector embeddings enable semantic search queries
- OpenRouter processes inference requests using stored embeddings

## Technology Stack

- **Language**: Rust
- **ML Infrastructure**:
  - Cloudflare AI Gateway (OCR, Embeddings via DeepInfra)
  - NuExtract Direct API (structured extraction)
- **Database**: SurrealDB (vector storage + metadata + structured data)
- **AI Inference**: OpenRouter
- **Data Format**: BAML (structured JSON output)
- **Integration**: ARDA Credit Server APIs

## Current Status

**Phase 1 Complete**: Document Upload API with S3 Storage
- REST API server built with Axum
- Document upload endpoint with async S3 upload
- OpenAPI/Swagger documentation
- LocalStack support for local development

**Next Phases**: OCR processing, embedding generation, and full pipeline integration

## Prerequisites

Before setting up the project, ensure you have:

- **Rust** (stable toolchain) - [Install Rust](https://rustup.rs/)
- **Docker & Docker Compose** - For running LocalStack locally
- **AWS Account** (production) or **LocalStack** (development) - For S3 storage
- **Cloudflare AI Gateway** - For OCR and embedding models (DeepInfra)
- **NuExtract API Key** - For structured extraction
- **SurrealDB** - [Install SurrealDB](https://surrealdb.com/install) (future phase)
- **ARDA Credit Server** - Access to ARDA Credit Server APIs (future phase)
- **OpenRouter API Key** - For AI inference capabilities (future phase)

## Setup Instructions

### 1. Clone the Repository

```bash
git clone <repository-url>
cd arda-ingest
```

### 2. Start LocalStack (for local development)

Start LocalStack with Docker Compose:

```bash
docker-compose up -d
```

This will:
- Start LocalStack on port 4566
- Automatically create the `arda-documents` S3 bucket

Verify LocalStack is running:

```bash
docker ps
# You should see the arda-localstack container running
```

### 3. Configure Environment

Copy the example environment file and configure it:

```bash
cp .env.example .env
```

For local development with LocalStack, the default `.env.example` values work out of the box:

```env
# Server Configuration
SERVER_HOST=127.0.0.1
SERVER_PORT=5678

# S3 Configuration (LocalStack)
S3_BUCKET_NAME=arda-documents
AWS_REGION=us-east-1
S3_ENDPOINT=http://localhost:4566
S3_USE_PATH_STYLE=true
AWS_ACCESS_KEY_ID=test
AWS_SECRET_ACCESS_KEY=test

# Logging
RUST_LOG=arda_ingest=debug,tower_http=debug
```

For production with AWS S3, update your `.env`:

```env
S3_BUCKET_NAME=your-production-bucket
AWS_REGION=us-east-1
# Remove or comment out S3_ENDPOINT and S3_USE_PATH_STYLE
# Set real AWS credentials:
AWS_ACCESS_KEY_ID=your_real_access_key
AWS_SECRET_ACCESS_KEY=your_real_secret_key
```

### 4. Build and Run

```bash
# Install dependencies and build
cargo build

# Run the service
cargo run
```

The server will start on `http://127.0.0.1:5678` by default.

For development with auto-reload (requires cargo-watch):

```bash
# Install cargo-watch
cargo install cargo-watch

# Run with auto-reload
cargo watch -x run
```

## Development Workflow

### Building

```bash
# Development build
cargo build

# Production build
cargo build --release
```

### Testing

```bash
# Run all tests
cargo test

# Run tests with output
cargo test -- --nocapture

# Run specific test
cargo test test_name
```

### Code Quality

```bash
# Format code
cargo fmt

# Lint code
cargo clippy

# Check without building
cargo check
```

### Contributing

1. Create a feature branch from `main`
2. Make your changes following Rust conventions
3. Write tests for new functionality
4. Run `cargo fmt` and `cargo clippy` before committing
5. Submit a pull request with a clear description

## Project Structure

```
arda-ingest/
├── src/
│   ├── main.rs           # Application entry point with Axum server
│   ├── config.rs         # Configuration management
│   ├── error.rs          # Error types and handling
│   ├── models/           # Data models
│   │   └── document.rs   # Document models and types
│   ├── services/         # Business logic services
│   │   └── s3.rs         # S3 client and operations
│   └── routes/           # HTTP request handlers
│       └── upload.rs     # Document upload endpoint
├── localstack-init/      # LocalStack initialization scripts
│   └── init-s3.sh        # Auto-create S3 bucket
├── Cargo.toml            # Rust dependencies
├── docker-compose.yml    # LocalStack setup
├── .env.example          # Environment template
├── .gitignore           # Git ignore rules
└── README.md             # This file
```

## API Documentation

Interactive API documentation is available via Swagger UI when the server is running:

**Swagger UI**: `http://127.0.0.1:5678/docs`

### Available Endpoints

#### POST `/api/v1/documents/upload`

Upload a document to S3. The endpoint accepts the document and returns immediately with a 200 response. The actual S3 upload happens asynchronously in the background.

**Request**:
- Method: `POST`
- Content-Type: `multipart/form-data`
- Body: Form data with `file` field
- Max file size: 1GB
- Supported formats: All document types

**Response** (200 OK):
```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "status": "uploading",
  "s3_key": "documents/550e8400-e29b-41d4-a716-446655440000/example.pdf",
  "filename": "example.pdf",
  "size_bytes": 1048576,
  "content_type": "application/pdf",
  "created_at": "2025-11-03T16:30:00Z"
}
```

**Example with curl**:
```bash
curl -X POST http://127.0.0.1:5678/api/v1/documents/upload \
  -F "file=@/path/to/document.pdf"
```

**Example with HTTPie**:
```bash
http -f POST http://127.0.0.1:5678/api/v1/documents/upload \
  file@/path/to/document.pdf
```

#### GET `/health`

Health check endpoint.

**Response** (200 OK):
```
OK
```

## Usage Examples

### Upload a Document

Using curl:
```bash
# Upload a PDF document
curl -X POST http://127.0.0.1:5678/api/v1/documents/upload \
  -F "file=@document.pdf" \
  -H "Accept: application/json"

# Response:
# {
#   "id": "...",
#   "status": "uploading",
#   "s3_key": "documents/.../document.pdf",
#   ...
# }
```

Using Python:
```python
import requests

url = "http://127.0.0.1:5678/api/v1/documents/upload"
files = {"file": open("document.pdf", "rb")}

response = requests.post(url, files=files)
print(response.json())
```

### Verify Upload to LocalStack

Check that the document was uploaded to LocalStack S3:

```bash
# Install awslocal CLI (if not already installed)
pip install awscli-local

# List objects in the bucket
awslocal s3 ls s3://arda-documents/documents/ --recursive
```

## License

[Specify your license here]

## Support

For questions or issues, please contact the ARDA development team.
