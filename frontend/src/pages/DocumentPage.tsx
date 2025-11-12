import { useParams, useNavigate } from 'react-router-dom';
import { useQuery } from '@tanstack/react-query';
import { ArrowLeft, Sparkles } from 'lucide-react';
import { api } from '../api/client';
import ProcessingStatus from '../components/ProcessingStatus';
import ChatInterface from '../components/ChatInterface';
import StructuredDataViewer from '../components/StructuredDataViewer';
import PriorityTasks from '../components/PriorityTasks';
import DocumentViewer from '../components/DocumentViewer';

export default function DocumentPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();

  // Poll document status every 2 seconds until complete
  const { data: document, isLoading: isLoadingStatus } = useQuery({
    queryKey: ['document', id],
    queryFn: () => api.getDocumentStatus(id!),
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 2000;

      const terminalStatuses = ['complete', 'failed', 'ocr_failed'];
      return terminalStatuses.includes(data.status) ? false : 2000;
    },
    enabled: !!id,
  });

  // Fetch extraction results when complete
  const { data: extraction } = useQuery({
    queryKey: ['extraction', id],
    queryFn: () => api.getExtraction(id!),
    enabled: !!id && document?.status === 'complete',
  });

  // Generate tasks automatically when complete
  const {
    data: tasksData,
    refetch: refetchTasks,
    isFetching: isGeneratingTasks,
  } = useQuery({
    queryKey: ['tasks', id],
    queryFn: () => api.generateTasks(id!),
    enabled: false, // Don't auto-fetch, only on demand
  });

  const handleGenerateTasks = () => {
    refetchTasks();
  };

  if (isLoadingStatus) {
    return (
      <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50 flex items-center justify-center">
        <div className="text-center">
          <div className="inline-flex items-center justify-center w-16 h-16 bg-gradient-to-br from-indigo-600 to-purple-600 rounded-2xl mb-4">
            <div className="w-8 h-8 border-3 border-white border-t-transparent rounded-full animate-spin"></div>
          </div>
          <p className="text-lg font-medium text-gray-700">Loading document...</p>
        </div>
      </div>
    );
  }

  if (!document) {
    return (
      <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50 flex items-center justify-center">
        <div className="text-center">
          <div className="text-6xl mb-4">❌</div>
          <p className="text-xl text-gray-700 mb-6">Document not found</p>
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

  const isComplete = document.status === 'complete';
  const canChat = isComplete;

  // Get S3 URL from the document data
  const s3Url = document.s3_url || '';

  return (
    <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50">
      {/* Header */}
      <div className="bg-white/80 backdrop-blur-sm border-b border-gray-200 sticky top-0 z-10 shadow-sm">
        <div className="max-w-[1800px] mx-auto px-6 py-4">
          <div className="flex items-center gap-4">
            <button
              onClick={() => navigate(-1)}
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
                <p className="text-sm text-gray-600">{document.filename}</p>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div className="max-w-[1800px] mx-auto p-6">
        <div className="space-y-6">
          {/* Processing Status */}
          <ProcessingStatus
            status={document.status}
            filename={document.filename}
            pageCount={document.ocr_metadata?.page_count}
            processingTimeMs={document.ocr_metadata?.processing_time_ms}
            errorMessage={document.error_message}
          />

          {/* Main Content Grid */}
          {canChat ? (
            <>
              {/* Document Viewer + Chat Interface */}
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                {/* Left: Document Viewer */}
                <div style={{ height: '700px' }}>
                  <DocumentViewer s3Url={s3Url} filename={document.filename} />
                </div>

                {/* Right: Chat Interface */}
                <div style={{ height: '700px' }}>
                  <ChatInterface documentId={id!} />
                </div>
              </div>

              {/* Structured Data Viewer + Priority Tasks */}
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                {/* Left: Structured Data */}
                <StructuredDataViewer
                  extractionResults={extraction?.extraction_results}
                  documentType={extraction?.document_type}
                  dealTapeData={document?.deal_tape_data}
                />

                {/* Right: Priority Tasks */}
                <PriorityTasks
                  tasks={tasksData?.tasks || []}
                  isLoading={isGeneratingTasks}
                  onGenerate={handleGenerateTasks}
                />
              </div>
            </>
          ) : (
            <div className="text-center py-16 bg-white/80 backdrop-blur-sm rounded-2xl border border-gray-200 shadow-lg">
              <div className="inline-flex items-center justify-center w-16 h-16 bg-gradient-to-br from-indigo-100 to-purple-100 rounded-full mb-4">
                <div className="w-8 h-8 border-3 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
              </div>
              <p className="text-xl font-semibold text-gray-700 mb-2">
                Processing your document...
              </p>
              <p className="text-gray-600">
                Chat and insights will be available once processing is complete.
              </p>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
