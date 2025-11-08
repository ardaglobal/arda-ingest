import axios from 'axios';
import type {
  DocumentResponse,
  ExtractionResponse,
  EmbeddingsResponse,
  ChatRequest,
  ChatResponse,
  TaskGenerationResponse,
  DocumentType,
} from './types';

const API_BASE_URL = import.meta.env.VITE_API_BASE_URL || 'http://localhost:5678';

const apiClient = axios.create({
  baseURL: API_BASE_URL,
  headers: {
    'Content-Type': 'application/json',
  },
});

export const api = {
  // Upload a document
  uploadDocument: async (
    file: File,
    documentType?: DocumentType
  ): Promise<DocumentResponse> => {
    const formData = new FormData();
    formData.append('file', file);
    if (documentType) {
      formData.append('document_type', documentType);
    }

    const response = await apiClient.post<DocumentResponse>(
      '/api/v1/documents/upload',
      formData,
      {
        headers: {
          'Content-Type': 'multipart/form-data',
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
};

export default apiClient;
