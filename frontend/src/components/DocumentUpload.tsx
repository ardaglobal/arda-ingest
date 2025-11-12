import { useState, useRef } from 'react';
import { useNavigate } from 'react-router-dom';
import { Upload, FileText, X, Sparkles, Zap } from 'lucide-react';
import { api } from '../api/client';

interface DocumentUploadProps {
  onUploadSuccess: (documentId: string) => void;
}

const MAX_FILE_SIZE = 1024 * 1024 * 1024; // 1GB

export default function DocumentUpload({ onUploadSuccess }: DocumentUploadProps) {
  const navigate = useNavigate();
  const [selectedFiles, setSelectedFiles] = useState<File[]>([]);
  const [isDragging, setIsDragging] = useState(false);
  const [isUploading, setIsUploading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
  };

  const validateFile = (file: File): string | null => {
    if (file.size > MAX_FILE_SIZE) {
      return `${file.name}: File size (${(file.size / 1024 / 1024).toFixed(1)}MB) exceeds maximum of 1GB`;
    }
    return null;
  };

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
    setError(null);

    const files = Array.from(e.dataTransfer.files);
    if (files.length > 0) {
      // Validate all files
      const validFiles: File[] = [];
      const errors: string[] = [];

      files.forEach(file => {
        const validationError = validateFile(file);
        if (validationError) {
          errors.push(validationError);
        } else {
          validFiles.push(file);
        }
      });

      if (errors.length > 0) {
        setError(errors.join(', '));
      }

      if (validFiles.length > 0) {
        setSelectedFiles(validFiles);
      }
    }
  };

  const handleFileSelect = (e: React.ChangeEvent<HTMLInputElement>) => {
    setError(null);
    const files = e.target.files;
    if (files && files.length > 0) {
      const fileArray = Array.from(files);

      // Validate all files
      const validFiles: File[] = [];
      const errors: string[] = [];

      fileArray.forEach(file => {
        const validationError = validateFile(file);
        if (validationError) {
          errors.push(validationError);
        } else {
          validFiles.push(file);
        }
      });

      if (errors.length > 0) {
        setError(errors.join(', '));
      }

      if (validFiles.length > 0) {
        setSelectedFiles(validFiles);
      }
    }
  };

  const handleUpload = async () => {
    if (selectedFiles.length === 0) return;

    setIsUploading(true);
    setError(null);

    try {
      if (selectedFiles.length === 1) {
        // Single file upload
        const response = await api.uploadDocument(selectedFiles[0]);
        onUploadSuccess(response.id);
      } else {
        // Batch upload
        const response = await api.uploadDocumentsBatch(selectedFiles);
        // Navigate to batch view with all document IDs
        if (response.documents && response.documents.length > 0) {
          const documentIds = response.documents.map(doc => doc.id).join(',');
          navigate(`/batch?ids=${documentIds}`);
        }
      }
    } catch (err: any) {
      setError(err.response?.data?.message || 'Failed to upload documents');
      setIsUploading(false);
    }
  };

  const clearFiles = () => {
    setSelectedFiles([]);
    setError(null);
    if (fileInputRef.current) {
      fileInputRef.current.value = '';
    }
  };

  const removeFile = (index: number) => {
    setSelectedFiles(prev => prev.filter((_, i) => i !== index));
  };

  return (
    <div className="min-h-screen bg-gradient-to-br from-indigo-50 via-white to-purple-50 flex items-center justify-center p-6">
      <div className="w-full max-w-3xl">
        {/* Header */}
        <div className="text-center mb-12">
          <div className="inline-flex items-center justify-center w-20 h-20 bg-gradient-to-br from-indigo-600 to-purple-600 rounded-2xl mb-6 shadow-lg shadow-indigo-500/30">
            <Sparkles className="w-10 h-10 text-white" />
          </div>
          <h1 className="text-5xl font-bold mb-4">
            <span className="bg-gradient-to-r from-indigo-600 to-purple-600 bg-clip-text text-transparent inline-block py-1">
              ARDA Intelligence
            </span>
          </h1>
          <p className="text-xl text-gray-600 max-w-2xl mx-auto">
            Transform your documents into actionable insights with AI-powered analysis
          </p>
        </div>

        {/* Upload Card */}
        <div className="bg-white rounded-3xl shadow-2xl shadow-indigo-500/10 overflow-hidden border border-gray-100">
          <div className="p-8">
            {/* Drop Zone */}
            <div
              onDragOver={handleDragOver}
              onDragLeave={handleDragLeave}
              onDrop={handleDrop}
              onClick={() => selectedFiles.length === 0 && fileInputRef.current?.click()}
              className={`
                relative border-2 border-dashed rounded-2xl p-12 text-center cursor-pointer
                transition-all duration-300
                ${isDragging
                  ? 'border-indigo-500 bg-indigo-50 scale-[1.02]'
                  : selectedFiles.length > 0
                  ? 'border-purple-300 bg-purple-50/50'
                  : 'border-gray-300 hover:border-indigo-400 hover:bg-gray-50'
                }
              `}
            >
              <input
                ref={fileInputRef}
                type="file"
                onChange={handleFileSelect}
                className="hidden"
                disabled={isUploading}
                accept=".pdf,.doc,.docx,.txt,.csv"
                multiple
              />

              {selectedFiles.length === 0 ? (
                <div className="space-y-4">
                  <div className="inline-flex items-center justify-center w-16 h-16 bg-gradient-to-br from-indigo-100 to-purple-100 rounded-full">
                    <Upload className="w-8 h-8 text-indigo-600" />
                  </div>
                  <div>
                    <p className="text-xl font-semibold text-gray-900 mb-2">
                      Drop your documents here
                    </p>
                    <p className="text-gray-500">
                      or click to browse • Multiple files supported • Max 1GB each
                    </p>
                  </div>
                </div>
              ) : (
                <div className="space-y-3">
                  {selectedFiles.map((file, index) => (
                    <div key={index} className="flex items-center justify-between bg-white p-4 rounded-xl shadow-md">
                      <div className="flex items-center gap-3">
                        <div className="w-12 h-12 bg-gradient-to-br from-indigo-500 to-purple-500 rounded-lg flex items-center justify-center shadow-lg">
                          <FileText className="w-6 h-6 text-white" />
                        </div>
                        <div className="text-left">
                          <p className="font-semibold text-gray-900">{file.name}</p>
                          <p className="text-sm text-gray-500">
                            {(file.size / 1024 / 1024).toFixed(2)} MB
                          </p>
                        </div>
                      </div>
                      {!isUploading && (
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            removeFile(index);
                          }}
                          className="p-2 hover:bg-gray-100 rounded-lg transition-colors"
                        >
                          <X className="w-5 h-5 text-gray-400" />
                        </button>
                      )}
                    </div>
                  ))}
                  {selectedFiles.length > 0 && (
                    <div className="flex items-center justify-center gap-4 pt-2">
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          fileInputRef.current?.click();
                        }}
                        className="text-indigo-600 hover:text-indigo-700 font-medium text-sm"
                      >
                        + Add more files
                      </button>
                      {selectedFiles.length > 1 && (
                        <>
                          <span className="text-gray-300">•</span>
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              clearFiles();
                            }}
                            className="text-red-600 hover:text-red-700 font-medium text-sm"
                          >
                            Clear all
                          </button>
                        </>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* Error Message */}
            {error && (
              <div className="mt-6 p-4 bg-red-50 border border-red-200 rounded-xl text-red-700 flex items-start gap-3">
                <div className="w-5 h-5 rounded-full bg-red-200 flex items-center justify-center flex-shrink-0 mt-0.5">
                  <span className="text-xs font-bold">!</span>
                </div>
                <p>{error}</p>
              </div>
            )}

            {/* Upload Button */}
            {selectedFiles.length > 0 && !isUploading && (
              <button
                onClick={handleUpload}
                className="mt-6 w-full py-4 px-6 bg-gradient-to-r from-indigo-600 to-purple-600 text-white rounded-xl font-semibold text-lg hover:shadow-xl hover:shadow-indigo-500/50 transition-all duration-300 flex items-center justify-center gap-2 group"
              >
                <Zap className="w-5 h-5 group-hover:scale-110 transition-transform" />
                {selectedFiles.length === 1 ? 'Analyze Document' : `Analyze ${selectedFiles.length} Documents`}
              </button>
            )}

            {/* Uploading State */}
            {isUploading && (
              <div className="mt-6 text-center">
                <div className="inline-flex items-center justify-center w-12 h-12 bg-gradient-to-br from-indigo-100 to-purple-100 rounded-full mb-3">
                  <div className="w-6 h-6 border-3 border-indigo-600 border-t-transparent rounded-full animate-spin"></div>
                </div>
                <p className="text-gray-600 font-medium">
                  {selectedFiles.length === 1 ? 'Processing your document...' : `Processing ${selectedFiles.length} documents...`}
                </p>
              </div>
            )}
          </div>

          {/* Features */}
          <div className="bg-gradient-to-br from-gray-50 to-indigo-50/30 px-8 py-6 border-t border-gray-100">
            <div className="grid grid-cols-3 gap-6">
              <div className="text-center">
                <div className="text-2xl mb-2">🔍</div>
                <p className="text-sm font-medium text-gray-700">Semantic Search</p>
              </div>
              <div className="text-center">
                <div className="text-2xl mb-2">🤖</div>
                <p className="text-sm font-medium text-gray-700">AI Chat</p>
              </div>
              <div className="text-center">
                <div className="text-2xl mb-2">📊</div>
                <p className="text-sm font-medium text-gray-700">Structured Data</p>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
