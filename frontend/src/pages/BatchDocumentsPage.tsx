import { useSearchParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Sparkles, FileText, CheckCircle2, XCircle, Clock, Loader2, AlertTriangle } from 'lucide-react';
import { api } from '../api/client';
import type { DocumentResponse, MappingDecision } from '../api/types';
import FieldMappingSuggestions from '../components/FieldMappingSuggestions';

export default function BatchDocumentsPage() {
  const [searchParams] = useSearchParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  // Get document IDs from query params
  const idsParam = searchParams.get('ids');
  const documentIds = idsParam ? idsParam.split(',') : [];

  // Poll batch document status every 2 seconds
  const { data: documents = [], isLoading, isError, error } = useQuery({
    queryKey: ['batchDocuments', documentIds],
    queryFn: () => api.getBatchDocumentStatus(documentIds),
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 2000;

      // Stop polling if all documents are in terminal states
      const terminalStatuses = ['complete', 'failed', 'ocr_failed'];
      const allComplete = data.every((doc: DocumentResponse) =>
        terminalStatuses.includes(doc.status)
      );
      return allComplete ? false : 2000;
    },
    enabled: documentIds.length > 0,
    retry: 3,
  });

  // Mutation for confirming field mappings
  const confirmMappingsMutation = useMutation({
    mutationFn: async ({ documentId, decisions }: { documentId: string; decisions: MappingDecision[] }) => {
      await api.confirmFieldMappings({ document_id: documentId, decisions });
    },
    onSuccess: () => {
      // Invalidate and refetch batch documents
      queryClient.invalidateQueries({ queryKey: ['batchDocuments', documentIds] });
    },
  });

  const getStatusIcon = (status: string) => {
    switch (status) {
      case 'complete':
        return <CheckCircle2 className="w-5 h-5 text-green-500" />;
      case 'failed':
      case 'ocr_failed':
        return <XCircle className="w-5 h-5 text-red-500" />;
      case 'pending_mapping_confirmation':
        return <AlertTriangle className="w-5 h-5 text-orange-500" />;
      case 'pending':
      case 'ocr_processing':
      case 'sectioning':
      case 'extracting':
        return <Loader2 className="w-5 h-5 text-blue-500 animate-spin" />;
      default:
        return <Clock className="w-5 h-5 text-gray-400" />;
    }
  };

  const getStatusColor = (status: string) => {
    switch (status) {
      case 'complete':
        return 'bg-green-50 border-green-200 text-green-700';
      case 'failed':
      case 'ocr_failed':
        return 'bg-red-50 border-red-200 text-red-700';
      case 'pending_mapping_confirmation':
        return 'bg-orange-50 border-orange-200 text-orange-700';
      case 'pending':
      case 'ocr_processing':
      case 'sectioning':
      case 'extracting':
        return 'bg-blue-50 border-blue-200 text-blue-700';
      default:
        return 'bg-gray-50 border-gray-200 text-gray-700';
    }
  };

  const getStatusLabel = (status: string) => {
    return status
      .split('_')
      .map(word => word.charAt(0).toUpperCase() + word.slice(1))
      .join(' ');
  };

  const completedCount = documents.filter((doc) => doc.status === 'complete').length;
  const failedCount = documents.filter((doc) =>
    doc.status === 'failed' || doc.status === 'ocr_failed'
  ).length;
  const pendingMappingCount = documents.filter((doc) => doc.status === 'pending_mapping_confirmation').length;
  const processingCount = documents.length - completedCount - failedCount - pendingMappingCount;

  // Get documents requiring mapping confirmation
  const documentsNeedingConfirmation = documents.filter(
    doc => doc.status === 'pending_mapping_confirmation' && doc.field_mapping_suggestions
  );

  // Handle errors
  if (isError) {
    return (
      <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50 flex items-center justify-center">
        <div className="text-center">
          <div className="text-6xl mb-4">❌</div>
          <p className="text-xl text-gray-700 mb-2">Failed to load documents</p>
          <p className="text-gray-600 mb-6">{error?.toString() || 'Unknown error'}</p>
          <button
            onClick={() => navigate('/')}
            className="px-6 py-3 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold hover:shadow-xl hover:shadow-indigo-500/50 transition-all"
          >
            Back to Upload
          </button>
        </div>
      </div>
    );
  }

  // Handle empty document list
  if (!isLoading && documentIds.length === 0) {
    return (
      <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50 flex items-center justify-center">
        <div className="text-center">
          <div className="text-6xl mb-4">📄</div>
          <p className="text-xl text-gray-700 mb-6">No documents found</p>
          <button
            onClick={() => navigate('/')}
            className="px-6 py-3 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold hover:shadow-xl hover:shadow-indigo-500/50 transition-all"
          >
            Upload Documents
          </button>
        </div>
      </div>
    );
  }

  // Loading state
  if (isLoading && documents.length === 0) {
    return (
      <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50 flex items-center justify-center">
        <div className="text-center">
          <div className="inline-flex items-center justify-center w-16 h-16 bg-gradient-to-br from-indigo-600 to-purple-600 rounded-2xl mb-4">
            <div className="w-8 h-8 border-3 border-white border-t-transparent rounded-full animate-spin"></div>
          </div>
          <p className="text-lg font-medium text-gray-700">Loading documents...</p>
          <p className="text-sm text-gray-500 mt-2">Document IDs: {documentIds.join(', ')}</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50">
      {/* Header */}
      <div className="bg-white/80 backdrop-blur-sm border-b border-gray-200 sticky top-0 z-10 shadow-sm">
        <div className="max-w-7xl mx-auto px-6 py-4">
          <div className="flex items-center gap-4">
            <button
              onClick={() => navigate('/')}
              className="p-2 hover:bg-indigo-100 rounded-lg transition-colors"
            >
              <ArrowLeft className="w-5 h-5 text-gray-700" />
            </button>
            <div className="flex items-center gap-3">
              <div className="w-10 h-10 bg-gradient-to-br from-indigo-600 to-purple-600 rounded-lg flex items-center justify-center shadow-lg">
                <Sparkles className="w-5 h-5 text-white" />
              </div>
              <div>
                <h1 className="text-xl font-bold text-gray-900">ARDA Intelligence</h1>
                <p className="text-sm text-gray-600">Batch Processing - {documents.length} Documents</p>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div className="max-w-7xl mx-auto p-6">
        <div className="space-y-6">
          {/* Field Mapping Confirmations */}
          {documentsNeedingConfirmation.length > 0 && (
            <div className="space-y-6">
              {documentsNeedingConfirmation.map((doc) => (
                <div key={doc.id}>
                  <div className="mb-4">
                    <h3 className="text-lg font-semibold text-gray-900 flex items-center gap-2">
                      <FileText className="w-5 h-5 text-indigo-600" />
                      {doc.filename}
                    </h3>
                    <p className="text-sm text-gray-600 mt-1">
                      CSV file requires field mapping confirmation before processing
                    </p>
                  </div>
                  {doc.field_mapping_suggestions && (
                    <FieldMappingSuggestions
                      suggestions={doc.field_mapping_suggestions}
                      onConfirm={(decisions) => {
                        confirmMappingsMutation.mutate({
                          documentId: doc.id,
                          decisions,
                        });
                      }}
                      isSubmitting={confirmMappingsMutation.isPending}
                    />
                  )}
                </div>
              ))}
            </div>
          )}

          {/* Summary Stats */}
          <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
            <div className="bg-green-50 border border-green-200 rounded-xl p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-green-600 font-medium">Completed</p>
                  <p className="text-3xl font-bold text-green-700 mt-1">{completedCount}</p>
                </div>
                <CheckCircle2 className="w-8 h-8 text-green-500" />
              </div>
            </div>

            <div className="bg-blue-50 border border-blue-200 rounded-xl p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-blue-600 font-medium">Processing</p>
                  <p className="text-3xl font-bold text-blue-700 mt-1">{processingCount}</p>
                </div>
                <Loader2 className="w-8 h-8 text-blue-500 animate-spin" />
              </div>
            </div>

            <div className="bg-orange-50 border border-orange-200 rounded-xl p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-orange-600 font-medium">Awaiting Review</p>
                  <p className="text-3xl font-bold text-orange-700 mt-1">{pendingMappingCount}</p>
                </div>
                <AlertTriangle className="w-8 h-8 text-orange-500" />
              </div>
            </div>

            <div className="bg-red-50 border border-red-200 rounded-xl p-4">
              <div className="flex items-center justify-between">
                <div>
                  <p className="text-sm text-red-600 font-medium">Failed</p>
                  <p className="text-3xl font-bold text-red-700 mt-1">{failedCount}</p>
                </div>
                <XCircle className="w-8 h-8 text-red-500" />
              </div>
            </div>
          </div>

          {/* Document List */}
          <div className="bg-white rounded-2xl shadow-xl shadow-indigo-500/10 border border-gray-100">
            <div className="p-6 border-b border-gray-100">
              <h2 className="text-xl font-semibold text-gray-900">Documents</h2>
              <p className="text-sm text-gray-600 mt-1">
                Click on a document to view details and analysis
              </p>
            </div>

            <div className="divide-y divide-gray-100">
              {documents.map((doc) => (
                <div
                  key={doc.id}
                  onClick={() => {
                    // Don't navigate if pending mapping confirmation
                    if (doc.status !== 'pending_mapping_confirmation') {
                      navigate(`/document/${doc.id}`);
                    }
                  }}
                  className={`p-6 transition-colors ${
                    doc.status === 'pending_mapping_confirmation'
                      ? 'cursor-default'
                      : 'hover:bg-gray-50 cursor-pointer'
                  }`}
                >
                  <div className="flex items-start gap-4">
                    {/* Icon */}
                    <div className="w-12 h-12 bg-gradient-to-br from-indigo-500 to-purple-500 rounded-lg flex items-center justify-center flex-shrink-0 shadow-lg">
                      <FileText className="w-6 h-6 text-white" />
                    </div>

                    {/* Content */}
                    <div className="flex-1 min-w-0">
                      <div className="flex items-start justify-between gap-4 mb-2">
                        <div className="flex-1 min-w-0">
                          <h3 className="text-lg font-semibold text-gray-900 truncate">
                            {doc.filename}
                          </h3>
                          {doc.error_message && (
                            <p className="text-sm text-red-600 mt-1">
                              Error: {doc.error_message}
                            </p>
                          )}
                        </div>

                        {/* Status Badge */}
                        <div className={`
                          flex items-center gap-2 px-3 py-1 rounded-full border text-sm font-medium
                          ${getStatusColor(doc.status)}
                        `}>
                          {getStatusIcon(doc.status)}
                          {getStatusLabel(doc.status)}
                        </div>
                      </div>

                      {/* Metadata */}
                      <div className="flex flex-wrap gap-4 text-sm text-gray-600">
                        <div className="flex items-center gap-1">
                          <Clock className="w-4 h-4" />
                          {new Date(doc.created_at).toLocaleString()}
                        </div>
                        {doc.ocr_metadata?.page_count && (
                          <div>
                            Pages: {doc.ocr_metadata.page_count}
                          </div>
                        )}
                        {doc.ocr_metadata?.processing_time_ms && (
                          <div>
                            Processing: {(doc.ocr_metadata.processing_time_ms / 1000).toFixed(1)}s
                          </div>
                        )}
                      </div>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* Actions */}
          {completedCount === documents.length && documents.length > 0 && (
            <div className="bg-gradient-to-r from-green-50 to-emerald-50 border border-green-200 rounded-2xl p-6 text-center">
              <div className="inline-flex items-center justify-center w-12 h-12 bg-green-100 rounded-full mb-3">
                <CheckCircle2 className="w-6 h-6 text-green-600" />
              </div>
              <h3 className="text-lg font-semibold text-gray-900 mb-2">
                All Documents Processed!
              </h3>
              <p className="text-gray-600 mb-4">
                All {documents.length} documents have been successfully processed and are ready for analysis.
              </p>
              <button
                onClick={() => navigate('/')}
                className="px-6 py-3 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold hover:shadow-xl hover:shadow-indigo-500/50 transition-all"
              >
                Upload More Documents
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
