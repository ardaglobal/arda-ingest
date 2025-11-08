import { useState } from 'react';
import { ChevronDown, ChevronRight, FileJson, Database } from 'lucide-react';
import type { ExtractionResult } from '../api/types';

interface StructuredDataViewerProps {
  extractionResults?: ExtractionResult[];
  documentType?: string;
}

export default function StructuredDataViewer({
  extractionResults,
  documentType,
}: StructuredDataViewerProps) {
  const [viewMode, setViewMode] = useState<'formatted' | 'raw'>('formatted');
  const [expandedSections, setExpandedSections] = useState<Set<string>>(
    new Set(['document_info', 'parties', 'financial_terms'])
  );

  if (!extractionResults || extractionResults.length === 0) {
    return (
      <div className="bg-white rounded-lg border border-gray-200 p-6">
        <h2 className="text-xl font-semibold mb-4">Structured Data</h2>
        <div className="text-center text-gray-500 py-8">
          <Database className="w-12 h-12 mx-auto mb-2 text-gray-300" />
          <p>No structured data available yet.</p>
          <p className="text-sm mt-1">Data will appear here once extraction is complete.</p>
        </div>
      </div>
    );
  }

  const extraction = extractionResults[0].extraction;
  const metadata = extractionResults[0].metadata;

  const toggleSection = (section: string) => {
    setExpandedSections((prev) => {
      const newSet = new Set(prev);
      if (newSet.has(section)) {
        newSet.delete(section);
      } else {
        newSet.add(section);
      }
      return newSet;
    });
  };

  const renderSection = (title: string, id: string, content: React.ReactNode) => {
    const isExpanded = expandedSections.has(id);

    return (
      <div className="border-b border-gray-200 last:border-b-0">
        <button
          onClick={() => toggleSection(id)}
          className="w-full flex items-center justify-between p-4 hover:bg-gray-50 transition-colors"
        >
          <h3 className="font-semibold text-gray-900">{title}</h3>
          {isExpanded ? (
            <ChevronDown className="w-5 h-5 text-gray-500" />
          ) : (
            <ChevronRight className="w-5 h-5 text-gray-500" />
          )}
        </button>
        {isExpanded && <div className="px-4 pb-4">{content}</div>}
      </div>
    );
  };

  const renderKeyValue = (key: string, value: any) => (
    <div className="grid grid-cols-3 gap-4 py-2 border-t border-gray-100 first:border-t-0">
      <span className="text-sm font-medium text-gray-600 capitalize">
        {key.replace(/_/g, ' ')}:
      </span>
      <span className="col-span-2 text-sm text-gray-900">
        {typeof value === 'object' ? JSON.stringify(value) : String(value || 'N/A')}
      </span>
    </div>
  );

  return (
    <div className="bg-white rounded-lg border border-gray-200">
      {/* Header */}
      <div className="p-4 border-b border-gray-200 flex items-center justify-between">
        <div>
          <h2 className="text-xl font-semibold">Structured Data</h2>
          {documentType && (
            <p className="text-sm text-gray-600 mt-1">
              Type: {documentType.replace(/_/g, ' ')}
            </p>
          )}
        </div>
        <div className="flex gap-2">
          <button
            onClick={() => setViewMode('formatted')}
            className={`px-3 py-1 text-sm rounded ${
              viewMode === 'formatted'
                ? 'bg-blue-600 text-white'
                : 'bg-gray-100 text-gray-700 hover:bg-gray-200'
            }`}
          >
            Formatted
          </button>
          <button
            onClick={() => setViewMode('raw')}
            className={`px-3 py-1 text-sm rounded flex items-center gap-1 ${
              viewMode === 'raw'
                ? 'bg-blue-600 text-white'
                : 'bg-gray-100 text-gray-700 hover:bg-gray-200'
            }`}
          >
            <FileJson className="w-4 h-4" />
            Raw JSON
          </button>
        </div>
      </div>

      {/* Content */}
      <div className="overflow-y-auto" style={{ maxHeight: '600px' }}>
        {viewMode === 'formatted' ? (
          <>
            {/* Document Info */}
            {renderSection(
              'Document Information',
              'document_info',
              <div className="space-y-1">
                {Object.entries(extraction.document_info).map(([key, value]) => (
                  <div key={key}>
                    {renderKeyValue(key, value)}
                  </div>
                ))}
              </div>
            )}

            {/* Parties */}
            {extraction.parties.length > 0 &&
              renderSection(
                `Parties (${extraction.parties.length})`,
                'parties',
                <div className="space-y-4">
                  {extraction.parties.map((party, index) => (
                    <div
                      key={index}
                      className="bg-gray-50 rounded p-3 space-y-1"
                    >
                      {renderKeyValue('role', party.role)}
                      {renderKeyValue('name', party.name)}
                      {renderKeyValue('description', party.description)}
                    </div>
                  ))}
                </div>
              )}

            {/* Financial Terms */}
            {extraction.financial_terms.length > 0 &&
              renderSection(
                `Financial Terms (${extraction.financial_terms.length})`,
                'financial_terms',
                <div className="space-y-4">
                  {extraction.financial_terms.map((term, index) => (
                    <div
                      key={index}
                      className="bg-gray-50 rounded p-3 space-y-1"
                    >
                      {renderKeyValue('type', term.term_type)}
                      {renderKeyValue('value', term.value)}
                      {renderKeyValue('description', term.description)}
                    </div>
                  ))}
                </div>
              )}

            {/* Dates */}
            {extraction.dates.length > 0 &&
              renderSection(
                `Dates (${extraction.dates.length})`,
                'dates',
                <div className="space-y-4">
                  {extraction.dates.map((date, index) => (
                    <div
                      key={index}
                      className="bg-gray-50 rounded p-3 space-y-1"
                    >
                      {renderKeyValue('type', date.date_type)}
                      {renderKeyValue('date', date.date)}
                      {renderKeyValue('description', date.description)}
                    </div>
                  ))}
                </div>
              )}

            {/* Responsibilities */}
            {extraction.responsibilities.length > 0 &&
              renderSection(
                `Responsibilities (${extraction.responsibilities.length})`,
                'responsibilities',
                <div className="space-y-4">
                  {extraction.responsibilities.map((resp, index) => (
                    <div
                      key={index}
                      className="bg-gray-50 rounded p-3 space-y-1"
                    >
                      {renderKeyValue('party', resp.party)}
                      {renderKeyValue('type', resp.responsibility_type)}
                      {renderKeyValue('description', resp.description)}
                    </div>
                  ))}
                </div>
              )}

            {/* Additional Fields */}
            {extraction.additional_fields && Object.keys(extraction.additional_fields).length > 0 &&
              renderSection(
                'Additional Fields',
                'additional_fields',
                <div className="space-y-1">
                  {Object.entries(extraction.additional_fields).map(([key, value]) => (
                    <div key={key}>
                      {renderKeyValue(key, value)}
                    </div>
                  ))}
                </div>
              )}

            {/* Metadata */}
            {renderSection(
              'Extraction Metadata',
              'metadata',
              <div className="space-y-1">
                {renderKeyValue('model_version', metadata.model_version)}
                {renderKeyValue('confidence', `${(metadata.confidence * 100).toFixed(1)}%`)}
                {renderKeyValue('processing_time', `${(metadata.processing_time_ms / 1000).toFixed(2)}s`)}
                {metadata.warnings.length > 0 && renderKeyValue('warnings', metadata.warnings.join(', '))}
              </div>
            )}
          </>
        ) : (
          <pre className="p-4 text-xs overflow-auto bg-gray-50">
            {JSON.stringify(extractionResults, null, 2)}
          </pre>
        )}
      </div>
    </div>
  );
}
