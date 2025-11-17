import { useState } from 'react';
import {
  CheckCircle2,
  XCircle,
  AlertCircle,
  ChevronDown,
  ChevronUp,
  Sparkles,
  Info,
  Database,
  Zap
} from 'lucide-react';
import type {
  FieldMappingSuggestion,
  CsvMappingSuggestions,
  MappingDecision
} from '../api/types';

interface FieldMappingSuggestionsProps {
  suggestions: CsvMappingSuggestions;
  onConfirm: (decisions: MappingDecision[]) => void;
  onCancel?: () => void;
  isSubmitting?: boolean;
}

type MappingStatus = 'approved' | 'rejected' | 'pending';

interface MappingState {
  suggestion: FieldMappingSuggestion;
  status: MappingStatus;
  rejectionReason?: string;
  targetField?: string; // Allow user to override target field
}

export default function FieldMappingSuggestions({
  suggestions,
  onConfirm,
  onCancel,
  isSubmitting = false,
}: FieldMappingSuggestionsProps) {
  // Initialize mapping states
  const [mappingStates, setMappingStates] = useState<Map<string, MappingState>>(() => {
    const initialStates = new Map<string, MappingState>();

    // Auto-approve cached mappings (high confidence, previously approved)
    suggestions.cached_mappings.forEach(s => {
      initialStates.set(s.source_field, {
        suggestion: s,
        status: 'approved',
      });
    });

    // Auto-approve high-confidence suggestions (≥0.7)
    suggestions.suggested_mappings.forEach(s => {
      initialStates.set(s.source_field, {
        suggestion: s,
        status: 'approved',
      });
    });

    // Mark uncertain mappings as pending (need review)
    suggestions.uncertain_mappings.forEach(s => {
      initialStates.set(s.source_field, {
        suggestion: s,
        status: 'pending',
      });
    });

    return initialStates;
  });

  const [expandedSections, setExpandedSections] = useState<Set<string>>(
    new Set(['uncertain']) // Start with uncertain mappings expanded
  );

  const toggleSection = (section: string) => {
    setExpandedSections(prev => {
      const next = new Set(prev);
      if (next.has(section)) {
        next.delete(section);
      } else {
        next.add(section);
      }
      return next;
    });
  };

  const updateMappingStatus = (
    sourceField: string,
    status: MappingStatus,
    rejectionReason?: string,
    customTargetField?: string
  ) => {
    setMappingStates(prev => {
      const next = new Map(prev);
      const current = next.get(sourceField);
      if (current) {
        next.set(sourceField, {
          ...current,
          status,
          rejectionReason,
          targetField: customTargetField || current.suggestion.target_field,
        });
      }
      return next;
    });
  };

  const handleConfirm = () => {
    const decisions: MappingDecision[] = [];

    mappingStates.forEach((state) => {
      decisions.push({
        source_field: state.suggestion.source_field,
        target_field: state.targetField || state.suggestion.target_field,
        approved: state.status === 'approved',
        rejection_reason: state.rejectionReason,
        confidence: state.suggestion.confidence,
      });
    });

    onConfirm(decisions);
  };

  const getConfidenceColor = (confidence: number) => {
    if (confidence >= 0.9) return 'text-green-600 bg-green-100';
    if (confidence >= 0.7) return 'text-blue-600 bg-blue-100';
    if (confidence >= 0.5) return 'text-yellow-600 bg-yellow-100';
    return 'text-orange-600 bg-orange-100';
  };

  const getConfidenceLabel = (confidence: number) => {
    if (confidence >= 0.9) return 'Very High';
    if (confidence >= 0.7) return 'High';
    if (confidence >= 0.5) return 'Medium';
    return 'Low';
  };

  const renderMappingCard = (
    suggestion: FieldMappingSuggestion,
    category: 'cached' | 'suggested' | 'uncertain'
  ) => {
    const state = mappingStates.get(suggestion.source_field);
    if (!state) return null;

    const isApproved = state.status === 'approved';
    const isRejected = state.status === 'rejected';
    const isPending = state.status === 'pending';

    let borderColor = 'border-gray-200';
    let bgColor = 'bg-white';

    if (category === 'uncertain') {
      borderColor = 'border-orange-300';
      bgColor = 'bg-orange-50/30';
    } else if (category === 'cached') {
      borderColor = 'border-green-300';
      bgColor = 'bg-green-50/30';
    }

    if (isApproved) {
      borderColor = 'border-green-400';
      bgColor = 'bg-green-50';
    } else if (isRejected) {
      borderColor = 'border-red-400';
      bgColor = 'bg-red-50';
    }

    return (
      <div
        key={suggestion.source_field}
        className={`${bgColor} ${borderColor} border-2 rounded-xl p-5 transition-all`}
      >
        <div className="flex items-start justify-between gap-4 mb-3">
          <div className="flex-1 min-w-0">
            <div className="flex items-center gap-2 mb-2">
              <h4 className="font-semibold text-gray-900 text-lg">
                {suggestion.source_field}
              </h4>
              {suggestion.from_cache && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 bg-purple-100 text-purple-700 text-xs font-medium rounded-full">
                  <Database className="w-3 h-3" />
                  Cached
                </span>
              )}
            </div>
            <div className="flex items-center gap-2 text-sm text-gray-600">
              <span>→</span>
              <span className="font-medium text-indigo-600">
                {state.targetField || suggestion.target_field}
              </span>
              <span className={`px-2 py-0.5 rounded-full text-xs font-medium ${getConfidenceColor(suggestion.confidence)}`}>
                {getConfidenceLabel(suggestion.confidence)} ({Math.round(suggestion.confidence * 100)}%)
              </span>
            </div>
          </div>

          {/* Status Badge */}
          <div className="flex items-center gap-2">
            {isApproved && (
              <CheckCircle2 className="w-6 h-6 text-green-600 flex-shrink-0" />
            )}
            {isRejected && (
              <XCircle className="w-6 h-6 text-red-600 flex-shrink-0" />
            )}
            {isPending && (
              <AlertCircle className="w-6 h-6 text-orange-600 flex-shrink-0" />
            )}
          </div>
        </div>

        {/* Explanation */}
        <p className="text-sm text-gray-700 mb-3 italic">
          <Info className="w-4 h-4 inline mr-1" />
          {suggestion.explanation}
        </p>

        {/* Sample Values */}
        {suggestion.sample_values.length > 0 && (
          <div className="mb-4">
            <p className="text-xs font-medium text-gray-600 mb-2">Sample Values:</p>
            <div className="flex flex-wrap gap-2">
              {suggestion.sample_values.slice(0, 5).map((value, idx) => (
                <span
                  key={idx}
                  className="px-2 py-1 bg-gray-100 text-gray-700 text-xs rounded border border-gray-200"
                >
                  {value}
                </span>
              ))}
            </div>
          </div>
        )}

        {/* Action Buttons */}
        <div className="flex gap-2">
          {!isApproved && (
            <button
              onClick={() => updateMappingStatus(suggestion.source_field, 'approved')}
              className="flex-1 px-4 py-2 bg-green-600 hover:bg-green-700 text-white rounded-lg font-medium text-sm transition-colors flex items-center justify-center gap-2"
            >
              <CheckCircle2 className="w-4 h-4" />
              Approve
            </button>
          )}
          {isApproved && !suggestion.from_cache && (
            <button
              onClick={() => updateMappingStatus(suggestion.source_field, 'pending')}
              className="flex-1 px-4 py-2 bg-gray-200 hover:bg-gray-300 text-gray-700 rounded-lg font-medium text-sm transition-colors"
            >
              Undo
            </button>
          )}
          {!isRejected && (
            <button
              onClick={() => updateMappingStatus(suggestion.source_field, 'rejected', 'User rejected')}
              className="flex-1 px-4 py-2 bg-red-600 hover:bg-red-700 text-white rounded-lg font-medium text-sm transition-colors flex items-center justify-center gap-2"
            >
              <XCircle className="w-4 h-4" />
              Reject
            </button>
          )}
        </div>
      </div>
    );
  };

  const approvedCount = Array.from(mappingStates.values()).filter(s => s.status === 'approved').length;
  const pendingCount = Array.from(mappingStates.values()).filter(s => s.status === 'pending').length;
  const rejectedCount = Array.from(mappingStates.values()).filter(s => s.status === 'rejected').length;

  return (
    <div className="bg-white rounded-2xl shadow-xl shadow-indigo-500/10 border border-gray-100 overflow-hidden">
      {/* Header */}
      <div className="bg-gradient-to-r from-indigo-600 to-purple-600 p-6 text-white">
        <div className="flex items-start gap-4">
          <div className="w-12 h-12 bg-white/20 backdrop-blur-sm rounded-xl flex items-center justify-center flex-shrink-0">
            <Sparkles className="w-6 h-6" />
          </div>
          <div className="flex-1">
            <h2 className="text-2xl font-bold mb-2">Field Mapping Suggestions</h2>
            <p className="text-indigo-100">
              Review AI-suggested mappings for your CSV columns. Cached mappings are pre-approved based on previous uploads.
            </p>
          </div>
        </div>

        {/* Stats */}
        <div className="grid grid-cols-3 gap-4 mt-6">
          <div className="bg-white/10 backdrop-blur-sm rounded-lg p-3 text-center">
            <p className="text-2xl font-bold">{approvedCount}</p>
            <p className="text-sm text-indigo-100">Approved</p>
          </div>
          <div className="bg-white/10 backdrop-blur-sm rounded-lg p-3 text-center">
            <p className="text-2xl font-bold">{pendingCount}</p>
            <p className="text-sm text-indigo-100">Pending</p>
          </div>
          <div className="bg-white/10 backdrop-blur-sm rounded-lg p-3 text-center">
            <p className="text-2xl font-bold">{rejectedCount}</p>
            <p className="text-sm text-indigo-100">Rejected</p>
          </div>
        </div>
      </div>

      <div className="p-6 space-y-6">
        {/* Cached Mappings (Previously Approved) */}
        {suggestions.cached_mappings.length > 0 && (
          <div>
            <button
              onClick={() => toggleSection('cached')}
              className="w-full flex items-center justify-between p-4 bg-green-50 hover:bg-green-100 rounded-lg transition-colors"
            >
              <div className="flex items-center gap-3">
                <Database className="w-5 h-5 text-green-600" />
                <div className="text-left">
                  <h3 className="font-semibold text-gray-900">
                    Cached Mappings ({suggestions.cached_mappings.length})
                  </h3>
                  <p className="text-sm text-gray-600">
                    Previously approved mappings from your upload history
                  </p>
                </div>
              </div>
              {expandedSections.has('cached') ? (
                <ChevronUp className="w-5 h-5 text-gray-500" />
              ) : (
                <ChevronDown className="w-5 h-5 text-gray-500" />
              )}
            </button>
            {expandedSections.has('cached') && (
              <div className="mt-4 space-y-4">
                {suggestions.cached_mappings.map(s => renderMappingCard(s, 'cached'))}
              </div>
            )}
          </div>
        )}

        {/* Suggested Mappings (High Confidence) */}
        {suggestions.suggested_mappings.length > 0 && (
          <div>
            <button
              onClick={() => toggleSection('suggested')}
              className="w-full flex items-center justify-between p-4 bg-blue-50 hover:bg-blue-100 rounded-lg transition-colors"
            >
              <div className="flex items-center gap-3">
                <Zap className="w-5 h-5 text-blue-600" />
                <div className="text-left">
                  <h3 className="font-semibold text-gray-900">
                    AI Suggestions ({suggestions.suggested_mappings.length})
                  </h3>
                  <p className="text-sm text-gray-600">
                    High-confidence mappings (&ge;70%) suggested by AI
                  </p>
                </div>
              </div>
              {expandedSections.has('suggested') ? (
                <ChevronUp className="w-5 h-5 text-gray-500" />
              ) : (
                <ChevronDown className="w-5 h-5 text-gray-500" />
              )}
            </button>
            {expandedSections.has('suggested') && (
              <div className="mt-4 space-y-4">
                {suggestions.suggested_mappings.map(s => renderMappingCard(s, 'suggested'))}
              </div>
            )}
          </div>
        )}

        {/* Uncertain Mappings (Needs Review) */}
        {suggestions.uncertain_mappings.length > 0 && (
          <div>
            <button
              onClick={() => toggleSection('uncertain')}
              className="w-full flex items-center justify-between p-4 bg-orange-50 hover:bg-orange-100 rounded-lg transition-colors"
            >
              <div className="flex items-center gap-3">
                <AlertCircle className="w-5 h-5 text-orange-600" />
                <div className="text-left">
                  <h3 className="font-semibold text-gray-900">
                    Uncertain Mappings ({suggestions.uncertain_mappings.length})
                  </h3>
                  <p className="text-sm text-gray-600">
                    Low-confidence mappings (&lt;70%) requiring manual review
                  </p>
                </div>
              </div>
              {expandedSections.has('uncertain') ? (
                <ChevronUp className="w-5 h-5 text-gray-500" />
              ) : (
                <ChevronDown className="w-5 h-5 text-gray-500" />
              )}
            </button>
            {expandedSections.has('uncertain') && (
              <div className="mt-4 space-y-4">
                {suggestions.uncertain_mappings.map(s => renderMappingCard(s, 'uncertain'))}
              </div>
            )}
          </div>
        )}

        {/* Action Buttons */}
        <div className="flex gap-4 pt-4 border-t border-gray-200">
          {onCancel && (
            <button
              onClick={onCancel}
              disabled={isSubmitting}
              className="px-6 py-3 bg-gray-200 hover:bg-gray-300 text-gray-700 rounded-xl font-semibold transition-colors disabled:opacity-50"
            >
              Cancel
            </button>
          )}
          <button
            onClick={handleConfirm}
            disabled={isSubmitting || pendingCount > 0}
            className="flex-1 px-6 py-3 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold hover:shadow-xl hover:shadow-indigo-500/50 transition-all disabled:opacity-50 disabled:cursor-not-allowed flex items-center justify-center gap-2"
          >
            {isSubmitting ? (
              <>
                <div className="w-5 h-5 border-2 border-white border-t-transparent rounded-full animate-spin"></div>
                Processing...
              </>
            ) : (
              <>
                <CheckCircle2 className="w-5 h-5" />
                Confirm Mappings & Start Processing
              </>
            )}
          </button>
        </div>

        {pendingCount > 0 && (
          <div className="bg-orange-50 border border-orange-200 rounded-lg p-4 text-center">
            <AlertCircle className="w-5 h-5 text-orange-600 inline mr-2" />
            <span className="text-orange-800">
              Please approve or reject all {pendingCount} pending mapping{pendingCount > 1 ? 's' : ''} before confirming
            </span>
          </div>
        )}
      </div>
    </div>
  );
}
