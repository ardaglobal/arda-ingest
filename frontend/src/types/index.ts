export interface Document {
  id: string;
  filename: string;
  status: string;
  size_bytes: number;
  content_type: string;
  created_at: string;
  updated_at: string;
  s3_url?: string;
  ocr_text?: string;
  extraction_results?: ExtractionResult[];
  error_message?: string;
}

export interface ExtractionResult {
  extraction: GeneralExtractionSchema;
  source_text: string;
  metadata: {
    model_version?: string;
    processing_time_ms?: number;
    confidence?: number;
    warnings: string[];
  };
}

export interface GeneralExtractionSchema {
  document_info: DocumentInfo;
  parties: Party[];
  financial_terms: FinancialTerm[];
  dates: DateInfo[];
  responsibilities: Responsibility[];
}

export interface DocumentInfo {
  document_type?: string;
  title?: string;
  summary?: string;
  governing_law?: string;
}

export interface Party {
  role?: string;
  name?: string;
  description?: string;
}

export interface FinancialTerm {
  term_type?: string;
  value?: string;
  description?: string;
}

export interface DateInfo {
  date_type?: string;
  date?: string;
  description?: string;
}

export interface Responsibility {
  party?: string;
  responsibility_type?: string;
  description?: string;
}

export interface ChatMessage {
  role: string;
  content: string;
}

export interface ChatRequest {
  document_id: string;
  message: string;
  conversation_history: ChatMessage[];
}

export interface ChatResponse {
  response: string;
  sources: SourceInfo[];
  usage?: TokenUsage;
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

export interface PriorityTask {
  title: string;
  description: string;
  priority: string;
  category: string;
}

export interface TaskGenerationResponse {
  document_id: string;
  tasks: PriorityTask[];
}

export interface DocumentStatusResponse {
  id: string;
  filename: string;
  status: string;
  ocr_text?: string;
  extraction_results?: ExtractionResult[];
  error_message?: string;
  retry_count: number;
  created_at: string;
  updated_at: string;
}
