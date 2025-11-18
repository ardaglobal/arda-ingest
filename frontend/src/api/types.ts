// API Response Types

export type DocumentStatus =
  | 'uploading'
  | 'uploaded'
  | 'pending_mapping_confirmation'
  | 'ocr_processing'
  | 'ocr_complete'
  | 'ocr_failed'
  | 'sectioning'
  | 'extracting'
  | 'validating'
  | 'pending_user_review'
  | 'inserting'
  | 'complete'
  | 'failed';

export type DocumentType =
  | 'credit_agreement'
  | 'fee_letter'
  | 'security_agreement'
  | 'guaranty'
  | 'assignment'
  | 'participation'
  | 'legal_opinion'
  | 'generic';

export interface DocumentResponse {
  id: string;
  status: DocumentStatus;
  s3_key: string;
  s3_url?: string;
  filename: string;
  size_bytes: number;
  content_type: string;
  created_at: string;
  updated_at?: string;
  error_message?: string | null;
  retry_count?: number;
  ocr_text?: string;
  ocr_metadata?: OcrMetadata;
  deal_tape_data?: any; // Deal tape JSON data for Excel/CSV files
  field_mapping_suggestions?: CsvMappingSuggestions; // Field mapping suggestions for CSV files
}

export interface OcrMetadata {
  page_count?: number;
  language?: string;
  confidence?: number;
  processing_time_ms?: number;
  model_version?: string;
  warnings?: string[];
}

export interface Party {
  role: string;
  name: string;
  description: string;
}

export interface FinancialTerm {
  term_type: string;
  value: string;
  description: string;
}

export interface DateEntry {
  date_type: string;
  date: string;
  description: string;
}

export interface Responsibility {
  party: string;
  responsibility_type: string;
  description: string;
}

export interface Covenant {
  covenant_type: string; // Financial, Reporting, Affirmative, Negative, Operational, Consent, Performance
  subtype: string;
  definition: string;
  test_frequency?: string;
  requirements: Record<string, any>;
  actions_on_breach: string[];
  section_reference?: string;
}

export interface DocumentInfo {
  document_type: string;
  title: string;
  summary: string;
  governing_law?: string;
  [key: string]: any; // Allow additional fields
}

export interface Extraction {
  document_info: DocumentInfo;
  parties: Party[];
  financial_terms: FinancialTerm[];
  dates: DateEntry[];
  responsibilities: Responsibility[];
  covenants?: Covenant[]; // Covenants for credit agreements
  additional_fields: Record<string, any>;
}

export interface ExtractionMetadata {
  model_version: string;
  processing_time_ms: number;
  confidence: number;
  warnings: string[];
}

export interface ExtractionResult {
  extraction: Extraction;
  source_text: string;
  metadata: ExtractionMetadata;
}

export interface ExtractionResponse {
  document_id: string;
  document_type?: string;
  extraction_results?: ExtractionResult[];
}

export interface EmbeddingChunkInfo {
  chunk_index: number;
  chunk_text: string;
  char_count: number;
}

export interface EmbeddingsResponse {
  document_id: string;
  chunks: EmbeddingChunkInfo[];
}

export interface ChatMessage {
  role: 'user' | 'assistant' | 'system';
  content: string;
}

export interface SourceInfo {
  chunk_id: string;
  chunk_text: string;
  similarity_score: number;
  chunk_index: number;
}

export interface TokenUsage {
  prompt_tokens: number;
  completion_tokens: number;
  total_tokens: number;
}

export interface ChatResponse {
  response: string;
  sources: SourceInfo[];
  usage?: TokenUsage;
}

export interface ChatRequest {
  document_id: string;
  message: string;
  conversation_history?: ChatMessage[];
}

export interface PriorityTask {
  title: string;
  description: string;
  priority: 'high' | 'medium' | 'low';
  category: string;
}

export interface TaskGenerationResponse {
  document_id: string;
  tasks: PriorityTask[];
}

// Field Mapping Types
export interface FieldMappingSuggestion {
  source_field: string;
  target_field: string;
  confidence: number;
  explanation: string;
  sample_values: string[];
  from_cache: boolean;
}

export interface CsvMappingSuggestions {
  total_columns: number;
  cached_mappings: FieldMappingSuggestion[];
  suggested_mappings: FieldMappingSuggestion[];
  uncertain_mappings: FieldMappingSuggestion[];
}

export interface MappingDecision {
  source_field: string;
  target_field: string;
  approved: boolean;
  rejection_reason?: string;
  confidence: number;
}

export interface ConfirmMappingsRequest {
  document_id: string;
  decisions: MappingDecision[];
}

export interface ConfirmExtractionResponse {
  message: string;
  document_id: string;
  status: string;
}
