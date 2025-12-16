import { useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Sparkles, CheckCircle2 } from 'lucide-react';
import { api } from '../api/client';
import ProcessingStatus from '../components/ProcessingStatus';
import ChatInterface from '../components/ChatInterface';
import StructuredDataViewer from '../components/StructuredDataViewer';
import PriorityTasks from '../components/PriorityTasks';
import DocumentViewer from '../components/DocumentViewer';
import DealExtractionViewer from '../components/DealExtractionViewer';
import DealForm from '../components/DealForm';
import type { DealExtractionResult } from '../api/types';

export default function DocumentPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  // State for deal form
  const [showDealForm, setShowDealForm] = useState(false);
  const [dealData, setDealData] = useState<DealExtractionResult | null>(null);

  // Poll document status every 2 seconds until complete or pending review
  const { data: document, isLoading: isLoadingStatus } = useQuery({
    queryKey: ['document', id],
    queryFn: () => api.getDocumentStatus(id!),
    refetchInterval: (query) => {
      const data = query.state.data;
      if (!data) return 2000;

      const terminalStatuses = ['complete', 'failed', 'ocr_failed', 'pending_user_review'];
      return terminalStatuses.includes(data.status) ? false : 2000;
    },
    enabled: !!id,
  });

  // Fetch extraction results when complete or pending review
  const { data: extraction } = useQuery({
    queryKey: ['extraction', id],
    queryFn: () => api.getExtraction(id!),
    enabled: !!id && (document?.status === 'complete' || document?.status === 'pending_user_review'),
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

  // Confirmation mutation for pending_user_review documents
  const confirmMutation = useMutation({
    mutationFn: async () => {
      if (!id) throw new Error('No document ID');
      // Pass deal data if edited, otherwise use extracted data (with fallback to extraction_results)
      const dataToConfirm = dealData || getDealData() || null;
      return await api.confirmExtraction(id, dataToConfirm);
    },
    onSuccess: () => {
      // Invalidate queries to refetch updated status
      queryClient.invalidateQueries({ queryKey: ['document', id] });
      queryClient.invalidateQueries({ queryKey: ['extraction', id] });
    },
  });

  // Skip mutation for testing - marks document as complete without inserting
  const skipMutation = useMutation({
    mutationFn: async () => {
      if (!id) throw new Error('No document ID');
      return await api.skipInsertion(id);
    },
    onSuccess: () => {
      // Invalidate queries to refetch updated status
      queryClient.invalidateQueries({ queryKey: ['document', id] });
      queryClient.invalidateQueries({ queryKey: ['extraction', id] });
    },
  });

  const handleConfirmExtraction = () => {
    confirmMutation.mutate();
  };

  const handleSkipInsertion = () => {
    skipMutation.mutate();
  };

  // Extract deal data from extraction_results if deal_extraction is empty
  const extractDealFromResults = () => {
    if (!document?.extraction_results?.[0]?.extraction) return null;

    const extraction = document.extraction_results[0].extraction;

    return {
      borrower_name: extraction.borrower || null,
      originator_name: extraction.lender || extraction.originator || null,
      investor_name: extraction.investor || extraction.lender || null,
      principal_amount: extraction.facility_amount?.toString() || null,
      interest_rate: extraction.interest_rate ? JSON.stringify(extraction.interest_rate) : null,
      confidence: null,
    } as DealExtractionResult;
  };

  // Get deal data - prefer deal_extraction, fallback to extraction_results
  const getDealData = () => {
    const dealFromExtraction = document?.deal_extraction?.deal;

    // Check if deal has actual data (not just confidence scores)
    const hasActualData = dealFromExtraction?.borrower_name ||
                         dealFromExtraction?.originator_name ||
                         dealFromExtraction?.principal_amount;

    if (hasActualData) {
      return dealFromExtraction;
    }

    // Fallback to extraction_results
    return extractDealFromResults();
  };

  // Deal form handlers
  const handleOpenDealForm = () => {
    // Initialize form with extracted data if available
    const dealData = getDealData();
    if (dealData) {
      setDealData(dealData);
    }
    setShowDealForm(true);
  };

  const handleSaveDeal = (data: DealExtractionResult) => {
    setDealData(data);
    setShowDealForm(false);
  };

  const handleCancelDealForm = () => {
    setShowDealForm(false);
  };

  // Check if deal data is valid (has required fields)
  // Check dealData if user edited, otherwise check extracted data
  const isDealDataValid = () => {
    const dataToCheck = dealData || getDealData();
    if (!dataToCheck) return false;
    return (
      dataToCheck.originator_name &&
      dataToCheck.originator_name.trim() !== '' &&
      dataToCheck.principal_amount &&
      dataToCheck.principal_amount.trim() !== ''
    );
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
  const isPendingReview = document.status === 'pending_user_review';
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
            createdAt={document.created_at}
            errorMessage={document.error_message}
            progressPercentage={document.progress_percentage}
          />

          {/* Deal Extraction Viewer */}
          {isPendingReview && (
            <DealExtractionViewer
              dealExtraction={document.deal_extraction ? {
                ...document.deal_extraction,
                deal: getDealData() || document.deal_extraction.deal
              } : null}
              dealExtractionError={document.deal_extraction_error}
              onEditDeal={handleOpenDealForm}
            />
          )}

          {/* Main Content Grid */}
          {isPendingReview ? (
            <>
              {/* Review and Confirmation UI */}
              <div className="bg-gradient-to-r from-orange-50 to-yellow-50 border-l-4 border-orange-500 rounded-lg p-4 mb-6">
                <div className="flex items-start gap-3">
                  <div className="flex-shrink-0">
                    <CheckCircle2 className="w-6 h-6 text-orange-600 mt-0.5" />
                  </div>
                  <div className="flex-1">
                    <h3 className="text-lg font-semibold text-gray-900 mb-1">
                      Review Extracted Data
                    </h3>
                    <p className="text-sm text-gray-700 mb-3">
                      The extraction is complete. Please review the structured data below and confirm to insert it into the database.
                    </p>
                  </div>
                </div>
              </div>

              {/* Document Viewer + Structured Data */}
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
                {/* Left: Document Viewer */}
                <div style={{ height: '700px' }}>
                  <DocumentViewer s3Url={s3Url} filename={document.filename} />
                </div>

                {/* Right: Structured Data */}
                <div style={{ height: '700px', overflow: 'auto' }}>
                  <StructuredDataViewer
                    extractionResults={extraction?.extraction_results}
                    documentType={extraction?.document_type}
                    dealTapeData={document?.deal_tape_data}
                    documentId={id}
                  />
                </div>
              </div>

              {/* Confirmation Buttons */}
              <div className="flex justify-center gap-4 mt-6">
                <button
                  onClick={handleSkipInsertion}
                  disabled={skipMutation.isPending || confirmMutation.isPending}
                  className="px-8 py-4 bg-gray-200 text-gray-700 rounded-xl font-semibold hover:bg-gray-300 transition-all disabled:opacity-50 disabled:cursor-not-allowed flex items-center gap-3 text-lg"
                >
                  {skipMutation.isPending ? (
                    <>
                      <div className="w-6 h-6 border-2 border-gray-700 border-t-transparent rounded-full animate-spin"></div>
                      Skipping...
                    </>
                  ) : (
                    'Skip (Testing)'
                  )}
                </button>
                <button
                  onClick={handleConfirmExtraction}
                  disabled={confirmMutation.isPending || skipMutation.isPending || !isDealDataValid()}
                  className="px-8 py-4 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold hover:shadow-xl hover:shadow-indigo-500/50 transition-all disabled:opacity-50 disabled:cursor-not-allowed flex items-center gap-3 text-lg"
                  title={!isDealDataValid() ? 'Please enter required deal information (Lender and Amount)' : ''}
                >
                  {confirmMutation.isPending ? (
                    <>
                      <div className="w-6 h-6 border-2 border-white border-t-transparent rounded-full animate-spin"></div>
                      Inserting Data...
                    </>
                  ) : (
                    <>
                      <CheckCircle2 className="w-6 h-6" />
                      Confirm & Insert Data
                    </>
                  )}
                </button>
              </div>

              {/* Error Display */}
              {(confirmMutation.isError || skipMutation.isError) && (
                <div className="bg-red-50 border border-red-200 rounded-lg p-4 text-center">
                  <p className="text-red-700 font-medium">
                    {confirmMutation.isError
                      ? `Failed to insert data: ${(confirmMutation.error as Error).message}`
                      : `Failed to skip: ${(skipMutation.error as Error).message}`
                    }
                  </p>
                  <p className="text-sm text-red-600 mt-1">
                    Please try again or contact support if the issue persists.
                  </p>
                </div>
              )}
            </>
          ) : canChat ? (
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
                  documentId={id}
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

      {/* Deal Form Modal */}
      {showDealForm && (
        <DealForm
          initialData={dealData || document?.deal_extraction?.deal}
          onSave={handleSaveDeal}
          onCancel={handleCancelDealForm}
        />
      )}
    </div>
  );
}
