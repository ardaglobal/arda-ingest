# NuExtract Project Schemas

These JSON files are **reference documentation** showing the extraction schemas configured in NuExtract cloud projects.

## Schema to Project ID Mapping

Each document type corresponds to a specific NuExtract project configured in their cloud UI:

- `credit_agreement.json` → Credit Agreement extraction schema
- `fee_letter.json` → Fee Letter extraction schema
- `security_agreement.json` → Security Agreement extraction schema
- `guaranty_document.json` → Guaranty extraction schema
- `participations.json` → Participation Agreement extraction schema
- `collateral.json` → Collateral extraction schema
- `covenant.json` → Covenant extraction schema

The actual project IDs are configured in the application's environment variables (see `.env.example`).

## How Extraction Works

The extraction pipeline follows this simplified flow:

1. **Document Upload** → Document is uploaded to the system
2. **OCR Processing** → PaddleOCR-VL extracts text from the document
3. **Classification** → Document type is determined (e.g., Credit Agreement, Fee Letter)
4. **Project Selection** → System selects the appropriate NuExtract project ID based on document type
5. **Extraction API Call**:
   ```bash
   curl -X POST "https://nuextract.ai/api/projects/{project_id}/extract" \
     -H "Authorization: Bearer $NUEXTRACT_API_KEY" \
     -H "Content-Type: text/plain" \
     --data-binary @document_text.txt
   ```
6. **JSON Response** → NuExtract returns structured JSON matching the project's schema
7. **Transformation** → JSON is transformed to ARDA taxonomy format
8. **Storage** → Data is inserted into SurrealDB via ARDA Credit Server APIs

## Important Notes

- **These schemas are NOT sent with API requests**. They are pre-configured in NuExtract's cloud project settings.
- The schemas shown here are for documentation purposes only - they help developers understand what fields NuExtract will extract.
- Schema updates must be made in the NuExtract cloud UI, not by modifying these files.
- The JSON files in this directory should match what's configured in the corresponding NuExtract projects.

## Schema Structure

NuExtract schemas use type annotations to guide extraction:

- `"verbatim-string"` - Extract exact text as-is
- `"number"` - Extract and parse as numeric value
- `"boolean"` - Extract yes/no determinations
- `"date-time"` - Extract and parse dates
- `["array"]` - Extract multiple items
- `{}` - Nested object structures

See individual schema files for complete field definitions.
