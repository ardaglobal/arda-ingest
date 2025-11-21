import { useState, useEffect } from 'react';
import { CheckCircle, Loader2, XCircle, Circle, Zap } from 'lucide-react';
import type { DocumentStatus } from '../api/types';

interface ProcessingStatusProps {
  status: DocumentStatus;
  filename: string;
  pageCount?: number;
  createdAt?: string; // ISO timestamp for live timer calculation
  errorMessage?: string | null;
  progressPercentage?: number;
}

interface Stage {
  id: DocumentStatus[];
  label: string;
  icon: string;
}

const DOCUMENT_STAGES: Stage[] = [
  { id: ['uploading', 'uploaded'], label: 'Upload', icon: '📤' },
  { id: ['ocr_processing', 'ocr_complete'], label: 'OCR', icon: '👁️' },
  { id: ['sectioning', 'extracting', 'validating'], label: 'Extraction', icon: '🧠' },
  { id: ['inserting', 'complete'], label: 'Complete', icon: '✨' },
];

const DEAL_TAPE_STAGES: Stage[] = [
  { id: ['uploading', 'uploaded'], label: 'Upload', icon: '📤' },
  { id: ['complete'], label: 'Complete', icon: '✨' },
];

const ERROR_STATUSES: DocumentStatus[] = ['ocr_failed', 'failed'];

// Detect if filename is a deal tape (Excel/CSV)
const isDealTape = (filename: string): boolean => {
  const ext = filename.split('.').pop()?.toLowerCase();
  return ['xlsx', 'xls', 'csv'].includes(ext || '');
};

export default function ProcessingStatus({
  status,
  filename,
  pageCount,
  createdAt,
  errorMessage,
  progressPercentage = 0,
}: ProcessingStatusProps) {
  const isError = ERROR_STATUSES.includes(status);
  const isComplete = status === 'complete';

  // Live timer: calculate elapsed time since document creation
  const [elapsedSeconds, setElapsedSeconds] = useState<number>(0);

  useEffect(() => {
    if (!createdAt) return;

    // Calculate initial elapsed time
    const startTime = new Date(createdAt).getTime();
    const updateElapsed = () => {
      const now = Date.now();
      const elapsed = (now - startTime) / 1000;
      setElapsedSeconds(elapsed);
    };

    // Update immediately
    updateElapsed();

    // Update every second if not complete
    if (!isComplete && !isError) {
      const interval = setInterval(updateElapsed, 1000);
      return () => clearInterval(interval);
    }
  }, [createdAt, isComplete, isError]);

  // Use different stages based on file type
  const STAGES = isDealTape(filename) ? DEAL_TAPE_STAGES : DOCUMENT_STAGES;

  const getCurrentStageIndex = (): number => {
    return STAGES.findIndex((stage) => stage.id.includes(status));
  };

  const currentStageIndex = getCurrentStageIndex();

  const getStageStatus = (stageIndex: number): 'complete' | 'current' | 'pending' | 'error' => {
    if (isError) {
      if (stageIndex < currentStageIndex) return 'complete';
      if (stageIndex === currentStageIndex) return 'error';
      return 'pending';
    }
    // If status is 'complete', all stages including the final one should be complete
    if (isComplete) {
      return stageIndex <= currentStageIndex ? 'complete' : 'pending';
    }
    if (stageIndex < currentStageIndex) return 'complete';
    if (stageIndex === currentStageIndex) return 'current';
    return 'pending';
  };

  return (
    <div className="bg-white rounded-2xl shadow-lg border border-gray-200 overflow-hidden">
      <div className="bg-gradient-to-r from-indigo-50 to-purple-50 px-6 py-4 border-b border-gray-200">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 bg-gradient-to-br from-indigo-600 to-purple-600 rounded-lg flex items-center justify-center">
            <Zap className="w-5 h-5 text-white" />
          </div>
          <div>
            <h2 className="text-lg font-bold text-gray-900">Processing Pipeline</h2>
            <p className="text-sm text-gray-600">{filename}</p>
          </div>
        </div>
      </div>

      <div className="p-6">
        {/* Pipeline Progress */}
        <div className="mb-6">
          <div className="flex items-center justify-between">
            {STAGES.map((stage, index) => {
              const stageStatus = getStageStatus(index);
              const isLast = index === STAGES.length - 1;

              return (
                <div key={stage.label} className="flex items-center flex-1">
                  <div className="flex flex-col items-center gap-2">
                    <div
                      className={`
                        relative flex items-center justify-center w-14 h-14 rounded-xl transition-all duration-300
                        ${
                          stageStatus === 'complete'
                            ? 'bg-gradient-to-br from-green-500 to-emerald-500 shadow-lg shadow-green-500/30'
                            : stageStatus === 'current'
                            ? 'bg-gradient-to-br from-indigo-500 to-purple-500 shadow-lg shadow-indigo-500/30 animate-pulse'
                            : stageStatus === 'error'
                            ? 'bg-gradient-to-br from-red-500 to-pink-500 shadow-lg shadow-red-500/30'
                            : 'bg-gray-100'
                        }
                      `}
                    >
                      {stageStatus === 'complete' ? (
                        <CheckCircle className="w-7 h-7 text-white" />
                      ) : stageStatus === 'current' ? (
                        <Loader2 className="w-7 h-7 text-white animate-spin" />
                      ) : stageStatus === 'error' ? (
                        <XCircle className="w-7 h-7 text-white" />
                      ) : (
                        <Circle className="w-7 h-7 text-gray-400" />
                      )}
                      <span className="absolute -top-1 -right-1 text-base">
                        {stage.icon}
                      </span>
                    </div>
                    <p
                      className={`
                        text-xs font-semibold text-center
                        ${stageStatus === 'pending' ? 'text-gray-400' : 'text-gray-700'}
                      `}
                    >
                      {stage.label}
                    </p>
                  </div>

                  {!isLast && (
                    <div className="flex-1 h-1 mx-3 rounded-full overflow-hidden bg-gray-100">
                      <div
                        className={`
                          h-full transition-all duration-500
                          ${
                            stageStatus === 'complete'
                              ? 'w-full bg-gradient-to-r from-green-500 to-emerald-500'
                              : 'w-0'
                          }
                        `}
                      />
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        </div>

        {/* Status Badge with Percentage */}
        <div className="flex items-center justify-center mb-6 gap-3">
          <div
            className={`
              inline-flex items-center gap-2 px-4 py-2 rounded-full font-semibold text-sm
              ${
                isComplete
                  ? 'bg-gradient-to-r from-green-500 to-emerald-500 text-white shadow-lg shadow-green-500/30'
                  : isError
                  ? 'bg-gradient-to-r from-red-500 to-pink-500 text-white shadow-lg shadow-red-500/30'
                  : 'bg-gradient-to-r from-indigo-500 to-purple-500 text-white shadow-lg shadow-indigo-500/30'
              }
            `}
          >
            {isComplete && '✨'}
            {isError && '⚠️'}
            {!isComplete && !isError && '⚡'}
            <span className="uppercase tracking-wide">
              {status.replace(/_/g, ' ')}
            </span>
          </div>

          {/* Progress Percentage Badge */}
          {!isError && (
            <div className="inline-flex items-center gap-2 px-4 py-2 rounded-full bg-gradient-to-r from-purple-100 to-indigo-100 border border-purple-200">
              <span className="text-2xl font-bold bg-gradient-to-r from-indigo-600 to-purple-600 bg-clip-text text-transparent">
                {progressPercentage}%
              </span>
            </div>
          )}
        </div>

        {/* Metadata Grid */}
        <div className="grid grid-cols-2 gap-4 mb-6">
          {/* Page Count - Show if available (after OCR completes) */}
          <div className="bg-gradient-to-br from-indigo-50 to-purple-50 rounded-xl p-4 text-center border border-indigo-100">
            {pageCount !== undefined ? (
              <>
                <div className="text-2xl font-bold text-indigo-600">{pageCount}</div>
                <div className="text-xs text-gray-600 font-medium mt-1">Pages</div>
              </>
            ) : (
              <>
                <div className="text-lg text-gray-400">—</div>
                <div className="text-xs text-gray-500 font-medium mt-1">Pages</div>
              </>
            )}
          </div>

          {/* Live Timer - Always show elapsed time */}
          <div className="bg-gradient-to-br from-amber-50 to-orange-50 rounded-xl p-4 text-center border border-amber-100">
            <div className="text-2xl font-bold text-amber-600">
              {elapsedSeconds > 0 ? `${elapsedSeconds.toFixed(1)}s` : '—'}
            </div>
            <div className="text-xs text-gray-600 font-medium mt-1">Time</div>
          </div>
        </div>

        {/* Error Message */}
        {errorMessage && (
          <div className="p-4 bg-gradient-to-r from-red-50 to-pink-50 border border-red-200 rounded-xl text-sm">
            <p className="font-semibold text-red-900 mb-1">❌ Error</p>
            <p className="text-red-700">{errorMessage}</p>
          </div>
        )}

        {/* Info Messages */}
        {status === 'ocr_processing' && (
          <div className="p-4 bg-gradient-to-r from-indigo-50 to-purple-50 border border-indigo-200 rounded-xl text-sm">
            <p className="text-indigo-900 font-medium">🔍 Extracting text from your document...</p>
          </div>
        )}

        {status === 'extracting' && (
          <div className="p-4 bg-gradient-to-r from-purple-50 to-pink-50 border border-purple-200 rounded-xl text-sm">
            <p className="text-purple-900 font-medium">🧠 Analyzing structure and extracting insights...</p>
          </div>
        )}

        {isComplete && (
          <div className="p-4 bg-gradient-to-r from-green-50 to-emerald-50 border border-green-200 rounded-xl text-sm">
            <p className="text-green-900 font-medium">✨ Document ready! Start chatting or explore the data.</p>
          </div>
        )}
      </div>
    </div>
  );
}
