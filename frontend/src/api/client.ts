import axios from 'axios';
import type {
  DocumentResponse,
  ExtractionResponse,
  EmbeddingsResponse,
  ChatRequest,
  ChatResponse,
  TaskGenerationResponse,
  ConfirmMappingsRequest,
  ConfirmExtractionResponse,
  CovenantQueryResponse,
  CollateralQueryResponse,
} from './types';

const API_BASE_URL = import.meta.env.VITE_API_BASE_URL || 'http://localhost:5678';

const apiClient = axios.create({
  baseURL: API_BASE_URL,
  headers: {
    'Content-Type': 'application/json',
  },
});

export const api = {
  // Upload a document (document type is automatically inferred during extraction)
  uploadDocument: async (file: File): Promise<DocumentResponse> => {
    const formData = new FormData();
    formData.append('file', file);

    const response = await apiClient.post<DocumentResponse>(
      '/api/v1/documents/upload',
      formData,
      {
        headers: {
          'Content-Type': 'multipart/form-data',
          'X-User-Id': 'user-123', // TODO: Replace with actual user ID from auth context
          'X-User-Email': 'user@example.com', // TODO: Replace with actual user email from auth context
        },
      }
    );
    return response.data;
  },

  // Upload multiple documents in a batch (document types are automatically inferred)
  uploadDocumentsBatch: async (files: File[]): Promise<{ documents: DocumentResponse[] }> => {
    const formData = new FormData();
    files.forEach(file => {
      formData.append('file', file);
    });

    const response = await apiClient.post<{ documents: DocumentResponse[] }>(
      '/api/v1/documents/upload/batch',
      formData,
      {
        headers: {
          'Content-Type': 'multipart/form-data',
          'X-User-Id': 'user-123', // TODO: Replace with actual user ID from auth context
          'X-User-Email': 'user@example.com', // TODO: Replace with actual user email from auth context
        },
      }
    );
    return response.data;
  },

  // Get document status
  getDocumentStatus: async (documentId: string): Promise<DocumentResponse> => {
    const response = await apiClient.get<DocumentResponse>(
      `/api/v1/documents/${documentId}/status`
    );
    return response.data;
  },

  // Get batch document status
  getBatchDocumentStatus: async (documentIds: string[]): Promise<DocumentResponse[]> => {
    const response = await apiClient.get<DocumentResponse[]>(
      `/api/v1/documents/batch/status?ids=${documentIds.join(',')}`
    );
    return response.data;
  },

  // List documents by status
  listDocumentsByStatus: async (status: string): Promise<DocumentResponse[]> => {
    const response = await apiClient.get<DocumentResponse[]>(
      `/api/v1/documents/by-status/${status}`
    );
    return response.data;
  },

  // Get extraction results
  getExtraction: async (documentId: string): Promise<ExtractionResponse> => {
    const response = await apiClient.get<ExtractionResponse>(
      `/api/v1/documents/${documentId}/extraction`
    );
    return response.data;
  },

  // Get embeddings
  getEmbeddings: async (documentId: string): Promise<EmbeddingsResponse> => {
    const response = await apiClient.get<EmbeddingsResponse>(
      `/api/v1/documents/${documentId}/embeddings`
    );
    return response.data;
  },

  // Chat with document
  chatWithDocument: async (request: ChatRequest): Promise<ChatResponse> => {
    const response = await apiClient.post<ChatResponse>('/api/v1/chat', request);
    return response.data;
  },

  // Generate priority tasks
  generateTasks: async (documentId: string): Promise<TaskGenerationResponse> => {
    const response = await apiClient.post<TaskGenerationResponse>(
      `/api/v1/documents/${documentId}/generate-tasks`
    );
    return response.data;
  },

  // Health check
  healthCheck: async (): Promise<string> => {
    const response = await apiClient.get<string>('/health');
    return response.data;
  },

  // Confirm field mappings for a CSV document
  confirmFieldMappings: async (request: ConfirmMappingsRequest): Promise<void> => {
    await apiClient.post(
      '/api/v1/documents/field-mappings/confirm',
      request
    );
  },

  // Confirm extraction results and trigger ARDA insertion
  confirmExtraction: async (
    documentId: string,
    dealData?: import('./types').DealExtractionResult | null
  ): Promise<ConfirmExtractionResponse> => {
    const response = await apiClient.post<ConfirmExtractionResponse>(
      `/api/v1/documents/${documentId}/confirm-extraction`,
      dealData ? { deal_data: dealData } : {}
    );
    return response.data;
  },

  // Skip insertion and mark document as complete (for testing)
  skipInsertion: async (documentId: string): Promise<ConfirmExtractionResponse> => {
    const response = await apiClient.post<ConfirmExtractionResponse>(
      `/api/v1/documents/${documentId}/skip-insertion`
    );
    return response.data;
  },

  // Get covenants for a document from dedicated covenants table
  getDocumentCovenants: async (
    documentId: string,
    filters?: {
      covenant_type?: string;
      subtype?: string;
      test_frequency?: string;
      search?: string;
      limit?: number;
      offset?: number;
    }
  ): Promise<CovenantQueryResponse> => {
    const params = new URLSearchParams();
    if (filters?.covenant_type) params.append('covenant_type', filters.covenant_type);
    if (filters?.subtype) params.append('subtype', filters.subtype);
    if (filters?.test_frequency) params.append('test_frequency', filters.test_frequency);
    if (filters?.search) params.append('search', filters.search);
    if (filters?.limit) params.append('limit', filters.limit.toString());
    if (filters?.offset) params.append('offset', filters.offset.toString());

    const queryString = params.toString();
    const url = `/api/v1/documents/${documentId}/covenants${queryString ? '?' + queryString : ''}`;

    const response = await apiClient.get<CovenantQueryResponse>(url);
    return response.data;
  },

  // Get all covenants across documents
  getAllCovenants: async (filters?: {
    document_id?: string;
    covenant_type?: string;
    subtype?: string;
    test_frequency?: string;
    search?: string;
    limit?: number;
    offset?: number;
  }): Promise<CovenantQueryResponse> => {
    const params = new URLSearchParams();
    if (filters?.document_id) params.append('document_id', filters.document_id);
    if (filters?.covenant_type) params.append('covenant_type', filters.covenant_type);
    if (filters?.subtype) params.append('subtype', filters.subtype);
    if (filters?.test_frequency) params.append('test_frequency', filters.test_frequency);
    if (filters?.search) params.append('search', filters.search);
    if (filters?.limit) params.append('limit', filters.limit.toString());
    if (filters?.offset) params.append('offset', filters.offset.toString());

    const queryString = params.toString();
    const url = `/api/v1/covenants${queryString ? '?' + queryString : ''}`;

    const response = await apiClient.get<CovenantQueryResponse>(url);
    return response.data;
  },

  // Get collaterals for a document from dedicated collaterals table
  getDocumentCollaterals: async (
    documentId: string,
    filters?: {
      grantor_name?: string;
      secured_party_name?: string;
      has_pledged_securities?: boolean;
      has_article_9?: boolean;
      has_real_property?: boolean;
      search?: string;
      limit?: number;
      offset?: number;
    }
  ): Promise<CollateralQueryResponse> => {
    const params = new URLSearchParams();
    if (filters?.grantor_name) params.append('grantor_name', filters.grantor_name);
    if (filters?.secured_party_name) params.append('secured_party_name', filters.secured_party_name);
    if (filters?.has_pledged_securities !== undefined) params.append('has_pledged_securities', filters.has_pledged_securities.toString());
    if (filters?.has_article_9 !== undefined) params.append('has_article_9', filters.has_article_9.toString());
    if (filters?.has_real_property !== undefined) params.append('has_real_property', filters.has_real_property.toString());
    if (filters?.search) params.append('search', filters.search);
    if (filters?.limit) params.append('limit', filters.limit.toString());
    if (filters?.offset) params.append('offset', filters.offset.toString());

    const queryString = params.toString();
    const url = `/api/v1/documents/${documentId}/collaterals${queryString ? '?' + queryString : ''}`;

    const response = await apiClient.get<CollateralQueryResponse>(url);
    return response.data;
  },

  // Get all collaterals across documents
  getAllCollaterals: async (filters?: {
    document_id?: string;
    grantor_name?: string;
    secured_party_name?: string;
    has_pledged_securities?: boolean;
    has_article_9?: boolean;
    has_real_property?: boolean;
    search?: string;
    limit?: number;
    offset?: number;
  }): Promise<CollateralQueryResponse> => {
    const params = new URLSearchParams();
    if (filters?.document_id) params.append('document_id', filters.document_id);
    if (filters?.grantor_name) params.append('grantor_name', filters.grantor_name);
    if (filters?.secured_party_name) params.append('secured_party_name', filters.secured_party_name);
    if (filters?.has_pledged_securities !== undefined) params.append('has_pledged_securities', filters.has_pledged_securities.toString());
    if (filters?.has_article_9 !== undefined) params.append('has_article_9', filters.has_article_9.toString());
    if (filters?.has_real_property !== undefined) params.append('has_real_property', filters.has_real_property.toString());
    if (filters?.search) params.append('search', filters.search);
    if (filters?.limit) params.append('limit', filters.limit.toString());
    if (filters?.offset) params.append('offset', filters.offset.toString());

    const queryString = params.toString();
    const url = `/api/v1/collaterals${queryString ? '?' + queryString : ''}`;

    const response = await apiClient.get<CollateralQueryResponse>(url);
    return response.data;
  },
};

export default apiClient;
