import { useState } from 'react';
import { ChevronDown, ChevronRight, FileJson, Database, Copy, Check } from 'lucide-react';
import type { ExtractionResult } from '../api/types';

interface StructuredDataViewerProps {
  extractionResults?: ExtractionResult[];
  documentType?: string;
  dealTapeData?: any; // Deal tape data for Excel/CSV files
}

export default function StructuredDataViewer({
  extractionResults,
  documentType,
  dealTapeData,
}: StructuredDataViewerProps) {
  const [viewMode, setViewMode] = useState<'formatted' | 'raw'>('formatted');
  const [expandedSections, setExpandedSections] = useState<Set<string>>(
    new Set(['document_info', 'parties', 'financial_terms', 'covenants'])
  );
  const [copied, setCopied] = useState(false);

  const handleCopyJson = () => {
    const jsonData = dealTapeData || extractionResults;
    if (jsonData) {
      navigator.clipboard.writeText(JSON.stringify(jsonData, null, 2));
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    }
  };

  // Show deal tape data if available
  if (dealTapeData) {
    return (
      <div className="bg-white rounded-lg border border-gray-200">
        <div className="p-4 border-b border-gray-200 flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Database className="w-5 h-5 text-indigo-600" />
            <h2 className="text-lg font-semibold text-gray-900">Deal Tape Data</h2>
          </div>
          <div className="flex gap-2">
            <button
              onClick={() => setViewMode(viewMode === 'formatted' ? 'raw' : 'formatted')}
              className="px-3 py-1.5 bg-gray-100 hover:bg-gray-200 rounded-lg text-sm font-medium text-gray-700 transition-colors"
            >
              {viewMode === 'formatted' ? 'View Raw' : 'View Formatted'}
            </button>
            {viewMode === 'raw' && (
              <button
                onClick={handleCopyJson}
                className="px-3 py-1.5 bg-gray-100 hover:bg-gray-200 rounded-lg text-sm font-medium text-gray-700 transition-colors flex items-center gap-1.5"
              >
                {copied ? (
                  <>
                    <Check className="w-4 h-4 text-green-600" />
                    <span className="text-green-600">Copied!</span>
                  </>
                ) : (
                  <>
                    <Copy className="w-4 h-4" />
                    Copy JSON
                  </>
                )}
              </button>
            )}
          </div>
        </div>

        <div className="p-4">
          {viewMode === 'raw' ? (
            <pre className="bg-gray-50 p-4 rounded-lg overflow-auto max-h-[600px] text-xs">
              {JSON.stringify(dealTapeData, null, 2)}
            </pre>
          ) : (
            <div className="space-y-4">
              <div className="bg-blue-50 border border-blue-200 rounded-lg p-4">
                <p className="text-sm text-blue-700">
                  <strong>{dealTapeData.total_rows || 0}</strong> total rows across{' '}
                  <strong>{dealTapeData.sheets?.length || 0}</strong> sheet(s)
                </p>
                <p className="text-xs text-blue-600 mt-1">
                  Format: {dealTapeData.format || 'unknown'}
                </p>
              </div>
              <div className="overflow-auto max-h-[500px]">
                <pre className="text-xs bg-gray-50 p-4 rounded-lg">
                  {JSON.stringify(dealTapeData, null, 2)}
                </pre>
              </div>
            </div>
          )}
        </div>
      </div>
    );
  }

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

  // Aggregate covenants from ALL sections (not just the first one)
  const aggregateCovenants = () => {
    const allCovenants: any[] = [];
    let totalSections = 0;
    let sectionsWithCovenants = 0;
    let totalCovenantsFound = 0;
    let filteredOut = 0;

    extractionResults.forEach((result, sectionIndex) => {
      totalSections++;

      // Check both direct covenants field and additional_fields.covenants
      let covenantsList: any[] = [];

      if (result.extraction.covenants && result.extraction.covenants.length > 0) {
        covenantsList = result.extraction.covenants;
      } else if (result.extraction.additional_fields?.covenants && Array.isArray(result.extraction.additional_fields.covenants)) {
        covenantsList = result.extraction.additional_fields.covenants;
      }

      if (covenantsList.length > 0) {
        sectionsWithCovenants++;
        totalCovenantsFound += covenantsList.length;

        covenantsList.forEach((covenant: any) => {
          // Only add covenants that have meaningful data
          if (covenant.covenant_type || covenant.definition || covenant.section_reference) {
            allCovenants.push({
              ...covenant,
              _sectionIndex: sectionIndex + 1, // Track which section it came from
            });
          } else {
            filteredOut++;
          }
        });
      }
    });

    console.log('🔍 Covenant Aggregation Debug:');
    console.log(`  Total sections: ${totalSections}`);
    console.log(`  Sections with covenants field: ${sectionsWithCovenants}`);
    console.log(`  Total covenants found: ${totalCovenantsFound}`);
    console.log(`  Filtered out (no meaningful data): ${filteredOut}`);
    console.log(`  Final covenant count: ${allCovenants.length}`);
    console.log('  First extraction result keys:', Object.keys(extractionResults[0]?.extraction || {}));

    // Check if covenants are in additional_fields instead
    const firstExtraction = extractionResults[0]?.extraction;
    if (firstExtraction?.additional_fields) {
      console.log('  📦 additional_fields found! Keys:', Object.keys(firstExtraction.additional_fields));
      if (firstExtraction.additional_fields.covenants) {
        console.log('  🎯 COVENANTS FOUND IN additional_fields!');
        console.log('  Covenant count in additional_fields:', firstExtraction.additional_fields.covenants?.length);
      }
    }

    return allCovenants;
  };

  const allCovenants = aggregateCovenants();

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

  const renderKeyValue = (key: string, value: any) => {
    // Don't render null, undefined, or empty string values
    if (value === null || value === undefined || value === '') {
      return null;
    }

    // Format the value
    let displayValue: string;
    if (typeof value === 'object') {
      displayValue = JSON.stringify(value);
    } else if (typeof value === 'boolean') {
      displayValue = value ? 'Yes' : 'No';
    } else {
      displayValue = String(value);
    }

    return (
      <div key={key} className="grid grid-cols-3 gap-4 py-2 border-t border-gray-100 first:border-t-0">
        <span className="text-sm font-medium text-gray-600 capitalize">
          {key.replace(/_/g, ' ')}:
        </span>
        <span className="col-span-2 text-sm text-gray-900">
          {displayValue}
        </span>
      </div>
    );
  };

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
          {viewMode === 'raw' && (
            <button
              onClick={handleCopyJson}
              className="px-3 py-1.5 bg-gray-100 hover:bg-gray-200 rounded-lg text-sm font-medium text-gray-700 transition-colors flex items-center gap-1.5"
            >
              {copied ? (
                <>
                  <Check className="w-4 h-4 text-green-600" />
                  <span className="text-green-600">Copied!</span>
                </>
              ) : (
                <>
                  <Copy className="w-4 h-4" />
                  Copy
                </>
              )}
            </button>
          )}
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
                {Object.entries(extraction.document_info)
                  .map(([key, value]) => renderKeyValue(key, value))
                  .filter(Boolean)}
                {Object.values(extraction.document_info).every(v => v === null || v === undefined || v === '') && (
                  <div className="text-sm text-gray-500 py-2">
                    No document information extracted yet
                  </div>
                )}
              </div>
            )}

            {/* ⭐ COVENANTS - Aggregated from ALL sections - PROMINENTLY DISPLAYED */}
            {allCovenants.length > 0 &&
              renderSection(
                `📋 Covenants (${allCovenants.length}) - All Sections`,
                'covenants',
                <div className="space-y-4">
                  {allCovenants.map((covenant, index) => {
                    // Render requirements as key-value pairs
                    const requirementEntries = covenant.requirements
                      ? Object.entries(covenant.requirements)
                          .map(([key, value]) => (
                            <div key={key} className="text-xs">
                              <span className="font-medium text-gray-600">{key.replace(/_/g, ' ')}:</span>{' '}
                              <span className="text-gray-900">{JSON.stringify(value)}</span>
                            </div>
                          ))
                      : [];

                    return (
                      <div
                        key={index}
                        className="border border-gray-200 rounded-lg p-4 space-y-3 hover:border-indigo-300 transition-colors"
                      >
                        {/* Covenant Type Badge */}
                        <div className="flex items-center gap-2">
                          <span className={`px-2 py-1 text-xs font-semibold rounded ${
                            covenant.covenant_type === 'Financial' ? 'bg-green-100 text-green-800' :
                            covenant.covenant_type === 'Reporting' ? 'bg-blue-100 text-blue-800' :
                            covenant.covenant_type === 'Affirmative' ? 'bg-purple-100 text-purple-800' :
                            covenant.covenant_type === 'Negative' ? 'bg-red-100 text-red-800' :
                            covenant.covenant_type === 'Operational' ? 'bg-orange-100 text-orange-800' :
                            covenant.covenant_type === 'Consent' ? 'bg-yellow-100 text-yellow-800' :
                            covenant.covenant_type === 'Performance' ? 'bg-indigo-100 text-indigo-800' :
                            'bg-gray-100 text-gray-800'
                          }`}>
                            {covenant.covenant_type}
                          </span>
                          {covenant.subtype && (
                            <span className="text-sm font-medium text-gray-900">{covenant.subtype}</span>
                          )}
                        </div>

                        {/* Definition */}
                        {covenant.definition && (
                          <div>
                            <div className="text-xs font-medium text-gray-600 mb-1">Definition:</div>
                            <div className="text-sm text-gray-900">{covenant.definition}</div>
                          </div>
                        )}

                        {/* Test Frequency */}
                        {covenant.test_frequency && (
                          <div className="flex items-center gap-2">
                            <span className="text-xs font-medium text-gray-600">Test Frequency:</span>
                            <span className="text-sm text-gray-900">{covenant.test_frequency}</span>
                          </div>
                        )}

                        {/* Requirements */}
                        {requirementEntries.length > 0 && (
                          <div>
                            <div className="text-xs font-medium text-gray-600 mb-2">Requirements:</div>
                            <div className="bg-gray-50 rounded p-2 space-y-1">
                              {requirementEntries}
                            </div>
                          </div>
                        )}

                        {/* Actions on Breach */}
                        {covenant.actions_on_breach && covenant.actions_on_breach.length > 0 && (
                          <div>
                            <div className="text-xs font-medium text-gray-600 mb-2">Actions on Breach:</div>
                            <div className="flex flex-wrap gap-1">
                              {covenant.actions_on_breach.map((action: string, actionIdx: number) => (
                                <span
                                  key={actionIdx}
                                  className="px-2 py-1 text-xs bg-red-50 text-red-700 rounded border border-red-200"
                                >
                                  {action}
                                </span>
                              ))}
                            </div>
                          </div>
                        )}

                        {/* Section Reference */}
                        {covenant.section_reference && (
                          <div className="text-xs text-gray-500 pt-2 border-t border-gray-200 flex items-center justify-between">
                            <span>Section: {covenant.section_reference}</span>
                            {covenant._sectionIndex && (
                              <span className="px-2 py-0.5 bg-gray-100 text-gray-600 rounded text-xs">
                                From section {covenant._sectionIndex}
                              </span>
                            )}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}

            {/* Parties */}
            {extraction.parties.length > 0 &&
              renderSection(
                `Parties (${extraction.parties.length})`,
                'parties',
                <div className="space-y-4">
                  {extraction.parties.map((party, index) => {
                    const fields = [
                      renderKeyValue('role', party.role),
                      renderKeyValue('name', party.name),
                      renderKeyValue('description', party.description),
                    ].filter(Boolean);

                    if (fields.length === 0) return null;

                    return (
                      <div
                        key={index}
                        className="bg-gray-50 rounded p-3 space-y-1"
                      >
                        {fields}
                      </div>
                    );
                  }).filter(Boolean)}
                </div>
              )}

            {/* Financial Terms */}
            {extraction.financial_terms.length > 0 &&
              renderSection(
                `Financial Terms (${extraction.financial_terms.length})`,
                'financial_terms',
                <div className="space-y-4">
                  {extraction.financial_terms.map((term, index) => {
                    const fields = [
                      renderKeyValue('type', term.term_type),
                      renderKeyValue('value', term.value),
                      renderKeyValue('description', term.description),
                    ].filter(Boolean);

                    if (fields.length === 0) return null;

                    return (
                      <div
                        key={index}
                        className="bg-gray-50 rounded p-3 space-y-1"
                      >
                        {fields}
                      </div>
                    );
                  }).filter(Boolean)}
                </div>
              )}

            {/* Dates */}
            {extraction.dates.length > 0 &&
              renderSection(
                `Dates (${extraction.dates.length})`,
                'dates',
                <div className="space-y-4">
                  {extraction.dates.map((date, index) => {
                    const fields = [
                      renderKeyValue('type', date.date_type),
                      renderKeyValue('date', date.date),
                      renderKeyValue('description', date.description),
                    ].filter(Boolean);

                    if (fields.length === 0) return null;

                    return (
                      <div
                        key={index}
                        className="bg-gray-50 rounded p-3 space-y-1"
                      >
                        {fields}
                      </div>
                    );
                  }).filter(Boolean)}
                </div>
              )}

            {/* Responsibilities */}
            {extraction.responsibilities.length > 0 &&
              renderSection(
                `Responsibilities (${extraction.responsibilities.length})`,
                'responsibilities',
                <div className="space-y-4">
                  {extraction.responsibilities.map((resp, index) => {
                    const fields = [
                      renderKeyValue('party', resp.party),
                      renderKeyValue('type', resp.responsibility_type),
                      renderKeyValue('description', resp.description),
                    ].filter(Boolean);

                    if (fields.length === 0) return null;

                    return (
                      <div
                        key={index}
                        className="bg-gray-50 rounded p-3 space-y-1"
                      >
                        {fields}
                      </div>
                    );
                  }).filter(Boolean)}
                </div>
              )}

            {/* Additional Fields */}
            {extraction.additional_fields && Object.keys(extraction.additional_fields).length > 0 &&
              renderSection(
                'Additional Fields',
                'additional_fields',
                <div className="space-y-1">
                  {Object.entries(extraction.additional_fields)
                    .map(([key, value]) => renderKeyValue(key, value))
                    .filter(Boolean)}
                </div>
              )}

            {/* Metadata */}
            {renderSection(
              'Extraction Metadata',
              'metadata',
              <div className="space-y-1">
                {[
                  renderKeyValue('model_version', metadata.model_version),
                  metadata.confidence !== null && metadata.confidence !== undefined
                    ? renderKeyValue('confidence', `${(metadata.confidence * 100).toFixed(1)}%`)
                    : null,
                  metadata.processing_time_ms
                    ? renderKeyValue('processing_time', `${(metadata.processing_time_ms / 1000).toFixed(2)}s`)
                    : null,
                  metadata.warnings && metadata.warnings.length > 0
                    ? renderKeyValue('warnings', metadata.warnings.join(', '))
                    : null,
                ].filter(Boolean)}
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
