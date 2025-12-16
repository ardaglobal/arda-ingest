import { useState, useEffect } from 'react';
import { ChevronDown, ChevronRight, FileJson, Database, Copy, Check, Loader2 } from 'lucide-react';
import type { ExtractionResult, CovenantRecord, CollateralRecord } from '../api/types';
import { api } from '../api/client';

interface StructuredDataViewerProps {
  extractionResults?: ExtractionResult[];
  documentType?: string;
  dealTapeData?: any; // Deal tape data for Excel/CSV files
  documentId?: string; // NEW: Required for covenant API calls
}

export default function StructuredDataViewer({
  extractionResults,
  documentType,
  dealTapeData,
  documentId,
}: StructuredDataViewerProps) {
  const [viewMode, setViewMode] = useState<'formatted' | 'raw'>('formatted');
  const [expandedSections, setExpandedSections] = useState<Set<string>>(
    new Set(['credit_agreement', 'fee_letter', 'collateral_package', 'covenants', 'collaterals'])
  );
  const [copied, setCopied] = useState(false);

  // State for covenant data from API
  const [covenantsData, setCovenantsData] = useState<{
    covenants: CovenantRecord[];
    loading: boolean;
    error: string | null;
    source: 'database' | 'extraction' | 'none';
  }>({
    covenants: [],
    loading: false,
    error: null,
    source: 'none',
  });

  // State for collateral data from API
  const [collateralsData, setCollateralsData] = useState<{
    collaterals: CollateralRecord[];
    loading: boolean;
    error: string | null;
    source: 'database' | 'extraction' | 'none';
  }>({
    collaterals: [],
    loading: false,
    error: null,
    source: 'none',
  });

  const [showDataSourceToggle, setShowDataSourceToggle] = useState(false);

  // Fetch covenants from database when component mounts
  useEffect(() => {
    if (!documentId) {
      console.warn('No documentId provided - cannot fetch covenants from database');
      return;
    }

    const fetchCovenants = async () => {
      setCovenantsData(prev => ({ ...prev, loading: true, error: null }));

      try {
        console.log('Fetching covenants from database for document:', documentId);
        const response = await api.getDocumentCovenants(documentId);

        console.log('Covenant API response:', {
          count: response.count,
          total: response.total,
          covenants: response.covenants,
        });

        setCovenantsData({
          covenants: response.covenants,
          loading: false,
          error: null,
          source: 'database',
        });

        // Enable toggle if extraction also has covenants
        if (extractionResults) {
          const extractionCovenants = aggregateCovenants();
          if (extractionCovenants.length > 0) {
            setShowDataSourceToggle(true);
          }
        }
      } catch (error) {
        console.error('Failed to fetch covenants from database:', error);

        // Fallback to extraction results
        if (extractionResults) {
          const extractionCovenants = aggregateCovenants();
          setCovenantsData({
            covenants: extractionCovenants as any, // Type conversion needed
            loading: false,
            error: `Failed to load from database: ${error instanceof Error ? error.message : String(error)}`,
            source: 'extraction',
          });
        } else {
          setCovenantsData({
            covenants: [],
            loading: false,
            error: `Failed to load from database: ${error instanceof Error ? error.message : String(error)}`,
            source: 'none',
          });
        }
      }
    };

    fetchCovenants();
  }, [documentId]);

  // Fetch collaterals from database when component mounts
  useEffect(() => {
    if (!documentId) {
      console.warn('No documentId provided - cannot fetch collaterals from database');
      return;
    }

    const fetchCollaterals = async () => {
      setCollateralsData(prev => ({ ...prev, loading: true, error: null }));

      try {
        console.log('Fetching collaterals from database for document:', documentId);
        const response = await api.getDocumentCollaterals(documentId);

        console.log('Collateral API response:', {
          count: response.count,
          total: response.total,
          collaterals: response.collaterals,
        });

        setCollateralsData({
          collaterals: response.collaterals,
          loading: false,
          error: null,
          source: 'database',
        });
      } catch (error) {
        console.error('Failed to fetch collaterals from database:', error);

        setCollateralsData({
          collaterals: [],
          loading: false,
          error: `Failed to load from database: ${error instanceof Error ? error.message : String(error)}`,
          source: 'none',
        });
      }
    };

    fetchCollaterals();
  }, [documentId]);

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

  // const allCovenants = aggregateCovenants(); // Unused - covenants fetched from API instead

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

  const renderSection = (title: React.ReactNode, id: string, content: React.ReactNode) => {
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
            {/* Document Info - Now using raw extraction JSON */}
            {renderSection(
              'Extraction Data',
              'extraction_data',
              <div className="space-y-1">
                {extraction && typeof extraction === 'object' ? (
                  Object.entries(extraction)
                    .filter(([key]) => !['covenants', 'collaterals'].includes(key))
                    .map(([key, value]) => renderKeyValue(key, value))
                    .filter(Boolean)
                ) : (
                  <div className="text-sm text-gray-500 py-2">
                    No extraction data available
                  </div>
                )}
              </div>
            )}

            {/* ⭐ COVENANTS - From Database API or Extraction Fallback */}
            {covenantsData.loading ? (
              <div className="border border-gray-200 rounded-lg p-6">
                <div className="flex items-center justify-center gap-3">
                  <Loader2 className="w-5 h-5 animate-spin text-indigo-600" />
                  <span className="text-sm text-gray-600">Loading covenants from database...</span>
                </div>
              </div>
            ) : covenantsData.covenants.length > 0 ? (
              renderSection(
                <div className="flex items-center justify-between w-full">
                  <span>📋 Covenants ({covenantsData.covenants.length})</span>
                  <div className="flex items-center gap-2">
                    {/* Data source indicator */}
                    <span className="text-xs px-2 py-1 rounded bg-gray-100 text-gray-600">
                      Source: {covenantsData.source === 'database' ? '🗄️ Database' : '📄 Extraction'}
                    </span>

                    {/* Toggle button if both sources available */}
                    {showDataSourceToggle && (
                      <button
                        onClick={async () => {
                          const newSource = covenantsData.source === 'database' ? 'extraction' : 'database';

                          if (newSource === 'extraction' && extractionResults) {
                            const extractionCovenants = aggregateCovenants();
                            setCovenantsData(prev => ({
                              ...prev,
                              covenants: extractionCovenants as unknown as CovenantRecord[],
                              source: 'extraction',
                            }));
                          } else if (newSource === 'database' && documentId) {
                            // Re-fetch from database
                            try {
                              const response = await api.getDocumentCovenants(documentId);
                              setCovenantsData({
                                covenants: response.covenants,
                                loading: false,
                                error: null,
                                source: 'database',
                              });
                            } catch (error) {
                              console.error('Failed to re-fetch covenants:', error);
                            }
                          }
                        }}
                        className="text-xs px-2 py-1 bg-indigo-100 hover:bg-indigo-200 text-indigo-700 rounded transition-colors"
                      >
                        Switch to {covenantsData.source === 'database' ? 'Extraction' : 'Database'}
                      </button>
                    )}
                  </div>
                </div>,
                'covenants',
                <div>
                  {/* Error message if fallback to extraction */}
                  {covenantsData.error && covenantsData.source === 'extraction' && (
                    <div className="mb-3 p-3 bg-yellow-50 border border-yellow-200 rounded text-sm text-yellow-800">
                      ⚠️ {covenantsData.error}
                      <br />
                      <span className="text-xs">Showing covenants from extraction results as fallback.</span>
                    </div>
                  )}

                  {/* Display matched subtype info for database covenants */}
                  {covenantsData.source === 'database' && covenantsData.covenants.some((c: CovenantRecord) => c.matched_subtype) && (
                    <div className="mb-3 p-3 bg-blue-50 border border-blue-200 rounded text-sm text-blue-800">
                      ℹ️ Covenants have been fuzzy-matched against standardized categories.
                      <br />
                      <span className="text-xs">Low-confidence matches are flagged for review.</span>
                    </div>
                  )}

                  <div className="space-y-4">
                    {covenantsData.covenants.map((covenant: CovenantRecord, index: number) => {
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
                        <div className="flex items-center gap-2 flex-wrap">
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

                          {/* Show matched subtype if different from original (database only) */}
                          {covenantsData.source === 'database' &&
                            'matched_subtype' in covenant &&
                            covenant.matched_subtype &&
                            covenant.matched_subtype !== covenant.subtype && (
                              <span className="text-xs px-2 py-1 bg-indigo-50 text-indigo-700 rounded border border-indigo-200">
                                Matched: {covenant.matched_subtype}
                                {'match_confidence_score' in covenant && covenant.match_confidence_score && (
                                  <span className="ml-1">
                                    ({((covenant.match_confidence_score as number) * 100).toFixed(0)}%)
                                  </span>
                                )}
                              </span>
                            )}

                          {/* Low confidence warning */}
                          {covenantsData.source === 'database' &&
                            'match_method' in covenant &&
                            covenant.match_method &&
                            (covenant.match_method === 'fuzzy_low' || covenant.match_method === 'no_match') && (
                              <span className="text-xs px-2 py-1 bg-yellow-50 text-yellow-700 rounded border border-yellow-200">
                                ⚠️ Needs Review
                              </span>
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
                          <div className="text-xs text-gray-500 pt-2 border-t border-gray-200">
                            Section: {covenant.section_reference}
                          </div>
                        )}

                        {/* Database metadata (only for database source) */}
                        {covenantsData.source === 'database' && 'created_at' in covenant && covenant.created_at && (
                          <div className="text-xs text-gray-400 pt-2 border-t border-gray-100">
                            Stored: {new Date(covenant.created_at).toLocaleString()}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
              )
            ) : (
              <div className="border border-gray-200 rounded-lg p-6">
                <div className="text-center text-gray-500">
                  <Database className="w-12 h-12 mx-auto mb-2 text-gray-300" />
                  <p>No covenants available
                    {covenantsData.source === 'database' && ' in database'}
                    {covenantsData.source === 'extraction' && ' in extraction results'}.
                  </p>
                  {covenantsData.error && (
                    <p className="text-xs text-red-600 mt-1">{covenantsData.error}</p>
                  )}
                </div>
              </div>
            )}

            {/* ⭐ COLLATERALS - From Database API */}
            {collateralsData.loading ? (
              <div className="border border-gray-200 rounded-lg p-6">
                <div className="flex items-center justify-center gap-3">
                  <Loader2 className="w-5 h-5 animate-spin text-indigo-600" />
                  <span className="text-sm text-gray-600">Loading collaterals from database...</span>
                </div>
              </div>
            ) : collateralsData.collaterals.length > 0 ? (
              renderSection(
                <div className="flex items-center justify-between w-full">
                  <span>🏦 Collateral Packages ({collateralsData.collaterals.length})</span>
                  <div className="flex items-center gap-2">
                    <span className="text-xs px-2 py-1 rounded bg-gray-100 text-gray-600">
                      Source: 🗄️ Database
                    </span>
                  </div>
                </div>,
                'collaterals',
                <div>
                  <div className="space-y-6">
                    {collateralsData.collaterals.map((collateral: CollateralRecord, index: number) => {
                      // Parse the collateral package JSON
                      let packageData: any = {};
                      try {
                        packageData = JSON.parse(collateral.collateral_package);
                      } catch (e) {
                        console.error('Failed to parse collateral package:', e);
                      }

                      return (
                        <div
                          key={collateral.id || index}
                          className="border border-gray-200 rounded-lg p-5 hover:shadow-md transition-shadow bg-white"
                        >
                          {/* Header with entity names */}
                          <div className="flex items-start justify-between mb-4">
                            <div>
                              <h4 className="font-semibold text-lg text-gray-900">
                                Security Agreement #{index + 1}
                              </h4>
                              <div className="text-sm text-gray-600 mt-1 space-y-1">
                                <div><span className="font-medium">Grantor:</span> {collateral.grantor_name}</div>
                                <div><span className="font-medium">Secured Party:</span> {collateral.secured_party_name}</div>
                                {collateral.match_confidence_score < 0.90 && (
                                  <div className="text-xs text-yellow-700 bg-yellow-50 px-2 py-1 rounded inline-block mt-1">
                                    ⚠️ Low confidence match ({(collateral.match_confidence_score * 100).toFixed(0)}%) - Review recommended
                                  </div>
                                )}
                              </div>
                            </div>
                            <div className="flex flex-col items-end gap-1">
                              {collateral.has_pledged_securities && (
                                <span className="text-xs px-2 py-1 bg-purple-100 text-purple-700 rounded">
                                  📜 Pledged Securities
                                </span>
                              )}
                              {collateral.has_article_9_collateral && (
                                <span className="text-xs px-2 py-1 bg-blue-100 text-blue-700 rounded">
                                  📋 Article 9 UCC
                                </span>
                              )}
                              {collateral.has_real_property && (
                                <span className="text-xs px-2 py-1 bg-green-100 text-green-700 rounded">
                                  🏘️ Real Property
                                </span>
                              )}
                              {collateral.perfection_required && (
                                <span className="text-xs px-2 py-1 bg-orange-100 text-orange-700 rounded">
                                  ⚖️ UCC Filing Required
                                </span>
                              )}
                            </div>
                          </div>

                          {/* Collateral Package Details */}
                          <div className="space-y-3">
                            {/* Key fields */}
                            {packageData.governing_law_jurisdiction && (
                              <div className="text-sm">
                                <span className="font-medium text-gray-700">Governing Law:</span>{' '}
                                <span className="text-gray-900">{packageData.governing_law_jurisdiction}</span>
                              </div>
                            )}

                            {/* Article 9 UCC Collateral Summary */}
                            {packageData.article_9_collateral && (
                              <div className="bg-gray-50 p-3 rounded text-sm">
                                <div className="font-medium text-gray-700 mb-2">Article 9 UCC Collateral:</div>
                                <div className="grid grid-cols-2 gap-2 text-xs">
                                  {packageData.article_9_collateral.accounts?.included && (
                                    <div className="flex items-center gap-1">
                                      <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                                      <span>Accounts</span>
                                    </div>
                                  )}
                                  {packageData.article_9_collateral.inventory?.included && (
                                    <div className="flex items-center gap-1">
                                      <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                                      <span>Inventory</span>
                                    </div>
                                  )}
                                  {packageData.article_9_collateral.equipment?.included && (
                                    <div className="flex items-center gap-1">
                                      <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                                      <span>Equipment</span>
                                    </div>
                                  )}
                                  {packageData.article_9_collateral.intellectual_property?.included && (
                                    <div className="flex items-center gap-1">
                                      <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                                      <span>Intellectual Property</span>
                                    </div>
                                  )}
                                  {packageData.article_9_collateral.deposit_accounts?.included && (
                                    <div className="flex items-center gap-1">
                                      <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                                      <span>Deposit Accounts</span>
                                    </div>
                                  )}
                                  {packageData.article_9_collateral.general_intangibles?.included && (
                                    <div className="flex items-center gap-1">
                                      <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                                      <span>General Intangibles</span>
                                    </div>
                                  )}
                                </div>
                              </div>
                            )}

                            {/* View Full Package Button */}
                            <button
                              onClick={() => {
                                const formatted = JSON.stringify(packageData, null, 2);
                                const newWindow = window.open('', '_blank');
                                if (newWindow) {
                                  newWindow.document.write(`<pre>${formatted}</pre>`);
                                }
                              }}
                              className="text-xs px-3 py-1 bg-indigo-100 hover:bg-indigo-200 text-indigo-700 rounded transition-colors"
                            >
                              View Full Collateral Package →
                            </button>
                          </div>

                          {/* Metadata footer */}
                          <div className="text-xs text-gray-400 pt-3 mt-3 border-t border-gray-100">
                            Stored: {new Date(collateral.created_at).toLocaleString()} |
                            Match Method: {collateral.match_method} |
                            Confidence: {(collateral.match_confidence_score * 100).toFixed(0)}%
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )
            ) : collateralsData.error ? (
              <div className="border border-gray-200 rounded-lg p-6">
                <div className="text-center text-gray-500">
                  <Database className="w-12 h-12 mx-auto mb-2 text-gray-300" />
                  <p>No collaterals available in database.</p>
                  <p className="text-xs text-red-600 mt-1">{collateralsData.error}</p>
                </div>
              </div>
            ) : null}

            {/* Parties */}
            {extraction.parties && Array.isArray(extraction.parties) && extraction.parties.length > 0 &&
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
            {extraction.financial_terms && Array.isArray(extraction.financial_terms) && extraction.financial_terms.length > 0 &&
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
            {extraction.dates && Array.isArray(extraction.dates) && extraction.dates.length > 0 &&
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
            {extraction.responsibilities && Array.isArray(extraction.responsibilities) && extraction.responsibilities.length > 0 &&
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
