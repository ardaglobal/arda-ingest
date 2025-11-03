# ARDA Ingestion Pipeline

A high-performance document ingestion and AI analysis pipeline built in Rust. This service processes uploaded documents through OCR, extracts structured data following the ARDA taxonomy, generates embeddings for semantic search, and stores results in SurrealDB.

## Architecture Overview

```
Document Upload
    ↓
DeepSeek OCR Model (Modal)
    ↓ [OCR text result + metadata]
    ├→ Text Processing Service
    │   ↓ [Split by sections]
    │   └→ Extract Model (Modal)
    │       ↓ [ARDA taxonomy structured data]
    │       └→ ARDA Credit Server APIs
    │           ↓
    │           └→ SurrealDB (structured BAML JSON)
    │
    └→ Text Embedding Model (Modal)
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
- Documents are streamed to the **DeepSeek OCR Model** hosted on Modal
- Returns extracted text and metadata from the document

### 3. Structured Data Extraction
- OCR text is broken down by sections
- Each section is processed by the **Extract Model** (Modal)
- Returns structured data following the ARDA taxonomy
- Structured output formatted as BAML JSON
- Data is inserted into the database via **ARDA Credit Server APIs**

### 4. Embedding Generation
- OCR text is sent to the **Text Embedding Model** (Modal)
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
- **ML Infrastructure**: Modal (hosting OCR, Extract, and Embedding models)
- **Database**: SurrealDB (vector storage + metadata + structured data)
- **AI Inference**: OpenRouter
- **Data Format**: BAML (structured JSON output)
- **Integration**: ARDA Credit Server APIs

## Prerequisites

Before setting up the project, ensure you have:

- **Rust** (stable toolchain) - [Install Rust](https://rustup.rs/)
- **Modal Account** - For accessing hosted ML models
- **SurrealDB** - [Install SurrealDB](https://surrealdb.com/install)
- **ARDA Credit Server** - Access to ARDA Credit Server APIs
- **OpenRouter API Key** - For AI inference capabilities

## Setup Instructions

### 1. Clone the Repository

```bash
git clone <repository-url>
cd arda-ingest
```

### 2. Configure Environment

Create a `.env` file in the project root:

```env
# Modal Configuration
MODAL_TOKEN_ID=your_modal_token_id
MODAL_TOKEN_SECRET=your_modal_token_secret

# SurrealDB Configuration
SURREALDB_URL=ws://localhost:8000/rpc
SURREALDB_USERNAME=root
SURREALDB_PASSWORD=root
SURREALDB_NAMESPACE=arda
SURREALDB_DATABASE=ingestion

# ARDA Credit Server
ARDA_CREDIT_API_URL=https://api.arda-credit.com
ARDA_CREDIT_API_KEY=your_api_key

# OpenRouter Configuration
OPENROUTER_API_KEY=your_openrouter_api_key

# Service Configuration
SERVER_HOST=127.0.0.1
SERVER_PORT=8080
```

### 3. Install Dependencies

```bash
cargo build
```

### 4. Run the Service

```bash
cargo run
```

For development with auto-reload:

```bash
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
│   ├── main.rs           # Application entry point
│   ├── models/           # Data models and types
│   ├── services/         # Business logic services
│   ├── handlers/         # HTTP request handlers
│   ├── clients/          # External service clients (Modal, ARDA Credit, OpenRouter)
│   └── db/               # Database operations
├── tests/                # Integration tests
├── Cargo.toml            # Rust dependencies
├── .env.example          # Environment template
└── README.md             # This file
```

## API Endpoints

Documentation for API endpoints will be added as development progresses.

## License

[Specify your license here]

## Support

For questions or issues, please contact the ARDA development team.
