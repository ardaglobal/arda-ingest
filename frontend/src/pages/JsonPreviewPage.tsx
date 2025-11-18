import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowLeft, Upload, FileJson } from 'lucide-react';
import StructuredDataViewer from '../components/StructuredDataViewer';

export default function JsonPreviewPage() {
  const navigate = useNavigate();
  const [extractionData, setExtractionData] = useState<any>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleFileRead = (fileContent: string) => {
    try {
      const json = JSON.parse(fileContent);

      // Check if it's an array of extraction results or wrapped in an object
      let extractionResults = json;
      if (json.extraction_results) {
        extractionResults = json.extraction_results;
      }

      // Validate structure
      if (!Array.isArray(extractionResults)) {
        throw new Error('Invalid format: Expected an array of extraction results');
      }

      setExtractionData(extractionResults);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Failed to parse JSON file');
      setExtractionData(null);
    }
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);

    const files = Array.from(e.dataTransfer.files);
    const jsonFile = files.find(f => f.name.endsWith('.json'));

    if (!jsonFile) {
      setError('Please drop a JSON file');
      return;
    }

    const reader = new FileReader();
    reader.onload = (event) => {
      const content = event.target?.result as string;
      handleFileRead(content);
    };
    reader.readAsText(jsonFile);
  };

  const handleFileSelect = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = (event) => {
      const content = event.target?.result as string;
      handleFileRead(content);
    };
    reader.readAsText(file);
  };

  return (
    <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50">
      {/* Header */}
      <div className="bg-white/80 backdrop-blur-sm border-b border-gray-200 sticky top-0 z-10 shadow-sm">
        <div className="max-w-[1800px] mx-auto px-6 py-4">
          <div className="flex items-center gap-4">
            <button
              onClick={() => navigate('/')}
              className="p-2 hover:bg-indigo-100 rounded-lg transition-colors"
            >
              <ArrowLeft className="w-5 h-5 text-gray-700" />
            </button>
            <div className="flex items-center gap-3">
              <div className="w-10 h-10 bg-gradient-to-br from-indigo-600 to-purple-600 rounded-lg flex items-center justify-center shadow-lg">
                <FileJson className="w-5 h-5 text-white" />
              </div>
              <div>
                <h1 className="text-xl font-bold text-gray-900">JSON Preview</h1>
                <p className="text-sm text-gray-600">Test extraction display with local JSON files</p>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div className="max-w-[1800px] mx-auto p-6">
        {!extractionData ? (
          <div className="space-y-6">
            {/* Upload Area */}
            <div
              onDrop={handleDrop}
              onDragOver={(e) => {
                e.preventDefault();
                setIsDragging(true);
              }}
              onDragLeave={() => setIsDragging(false)}
              className={`
                border-2 border-dashed rounded-2xl p-12 text-center transition-all
                ${isDragging
                  ? 'border-indigo-500 bg-indigo-50'
                  : 'border-gray-300 bg-white hover:border-indigo-400'
                }
              `}
            >
              <Upload className={`w-16 h-16 mx-auto mb-4 ${isDragging ? 'text-indigo-600' : 'text-gray-400'}`} />
              <h3 className="text-xl font-semibold text-gray-900 mb-2">
                Drop your extraction.json file here
              </h3>
              <p className="text-gray-600 mb-6">
                Or click to browse and select a file
              </p>

              <label className="inline-flex items-center gap-2 px-6 py-3 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold hover:shadow-xl hover:shadow-indigo-500/50 transition-all cursor-pointer">
                <FileJson className="w-5 h-5" />
                Select JSON File
                <input
                  type="file"
                  accept=".json"
                  onChange={handleFileSelect}
                  className="hidden"
                />
              </label>
            </div>

            {/* Error Display */}
            {error && (
              <div className="bg-red-50 border border-red-200 rounded-lg p-4">
                <p className="text-red-700 font-medium">Error: {error}</p>
              </div>
            )}

            {/* Instructions */}
            <div className="bg-blue-50 border border-blue-200 rounded-lg p-4">
              <h4 className="font-semibold text-blue-900 mb-2">How to use:</h4>
              <ul className="text-sm text-blue-800 space-y-1 list-disc list-inside">
                <li>Drag and drop your extraction.json file into the area above</li>
                <li>The file should contain an array of extraction results</li>
                <li>All covenants from all sections will be aggregated and displayed</li>
                <li>Perfect for testing the covenant UI without re-running extraction!</li>
              </ul>
            </div>
          </div>
        ) : (
          <div className="space-y-6">
            {/* Success Message */}
            <div className="bg-green-50 border border-green-200 rounded-lg p-4 flex items-center justify-between">
              <div>
                <p className="text-green-700 font-medium">
                  ✓ JSON loaded successfully! Showing {extractionData.length} sections
                </p>
              </div>
              <button
                onClick={() => {
                  setExtractionData(null);
                  setError(null);
                }}
                className="px-4 py-2 bg-white border border-green-300 text-green-700 rounded-lg hover:bg-green-50 transition-colors"
              >
                Load Different File
              </button>
            </div>

            {/* Structured Data Viewer */}
            <StructuredDataViewer
              extractionResults={extractionData}
              documentType="Credit Agreement"
            />
          </div>
        )}
      </div>
    </div>
  );
}
