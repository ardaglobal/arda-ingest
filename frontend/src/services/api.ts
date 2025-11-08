import axios from 'axios';
import type {
  ChatRequest,
  ChatResponse,
  DocumentStatusResponse,
  TaskGenerationResponse,
  ExtractionResult,
} from '../types';

const API_BASE_URL = import.meta.env.VITE_API_BASE_URL || 'http://localhost:5678';

const api = axios.create({
  baseURL: API_BASE_URL,
  headers: {
    'Content-Type': 'application/json',
  },
});

export const documentApi = {
  // Upload a document
  upload: async (file: File, documentType?: string): Promise<{ id: string }> => {
    const formData = new FormData();
    formData.append('file', file);
    if (documentType) {
      formData.append('document_type', documentType);
    }

    const response = await api.post('/api/v1/documents/upload', formData, {
      headers: {
        'Content-Type': 'multipart/form-data',
      },
    });
    return response.data;
  },

  // Get document status
  getStatus: async (documentId: string): Promise<DocumentStatusResponse> => {
    const response = await api.get(`/api/v1/documents/${documentId}/status`);
    return response.data;
  },

  // Get extraction results
  getExtraction: async (documentId: string): Promise<{
    document_id: string;
    extraction_results?: ExtractionResult[];
    document_type?: string;
  }> => {
    const response = await api.get(`/api/v1/documents/${documentId}/extraction`);
    return response.data;
  },

  // Get embeddings
  getEmbeddings: async (documentId: string): Promise<{
    document_id: string;
    chunks: Array<{
      chunk_index: number;
      chunk_text: string;
      char_count: number;
    }>;
  }> => {
    const response = await api.get(`/api/v1/documents/${documentId}/embeddings`);
    return response.data;
  },
};

export const chatApi = {
  // Send a chat message
  sendMessage: async (request: ChatRequest): Promise<ChatResponse> => {
    const response = await api.post('/api/v1/chat', request);
    return response.data;
  },

  // Generate priority tasks
  generateTasks: async (documentId: string): Promise<TaskGenerationResponse> => {
    const response = await api.post(`/api/v1/documents/${documentId}/generate-tasks`);
    return response.data;
  },
};

export default api;
