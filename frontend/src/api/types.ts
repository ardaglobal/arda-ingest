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
  progress_percentage?: number;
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
  deal_extraction?: DealExtraction; // Deal extraction data for credit agreements
  deal_extraction_error?: string | null; // Error message if deal extraction failed
  total_processing_time_seconds?: number; // Total time from upload to current state
  extraction_results?: ExtractionResult[]; // Merged extraction results from NuExtract (combines all pages into complete JSON)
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
  extraction: Record<string, any>; // Raw JSON from NuExtract (document-type-specific)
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

// Deal Extraction Types
export interface DealExtraction {
  document_id: string;
  deal: DealExtractionResult | null;
  extracted_at: string;
  confirmed: boolean;
  loan_tape_id?: string | null;
  extraction_error?: string;
}

export interface DealExtractionResult {
  // Core fields (minimum required)
  originator_name?: string | null; // Lender
  principal_amount?: string | null; // Amount

  // Optional party fields
  investor_name?: string | null;
  borrower_name?: string | null;

  // Optional financial fields
  outstanding_balance?: string | null;
  interest_rate?: string | null;
  deal_status?: string | null;
  originated_at?: string | null;
  maturity_date?: string | null;

  // Optional metadata
  custom_deal_id?: string | null;
  title?: string | null;
  description?: string | null;
  industry?: string | null;
  asset_class?: string | null;
  region?: string | null;
  risk_level?: string | null;
  payment_frequency?: string | null;

  // Optional collateral fields
  collateral_type?: string | null;
  collateral_value?: string | null;
  ltv_ratio?: string | null;
  dscr?: string | null;
  credit_score?: string | null;

  // Confidence score
  confidence?: number | null;
}

// Covenant Query Types
export interface CovenantQueryResponse {
  covenants: CovenantRecord[];
  total: number;
  count: number;
  limit: number;
  offset: number;
}

export interface CovenantRecord extends Covenant {
  id: string;
  document_id: string;
  user_id: string;
  matched_subtype?: string;
  match_confidence_score?: number;
  match_method?: string;
  extraction_result_index: number;
  created_at: string;
  updated_at: string;
}

export interface CollateralQueryResponse {
  collaterals: CollateralRecord[];
  total: number;
  count: number;
  limit: number;
  offset: number;
}

export interface CollateralRecord {
  id: string;
  document_id: string;
  user_id: string;
  grantor_name: string;
  secured_party_name: string;
  normalized_grantor: string;
  normalized_secured_party: string;
  match_confidence_score: number;
  match_method: string;
  collateral_package: string; // JSON string of full CollateralPackage
  has_pledged_securities: boolean;
  has_article_9_collateral: boolean;
  has_real_property: boolean;
  perfection_required: boolean;
  extraction_result_index: number;
  created_at: string;
  updated_at: string;
}
