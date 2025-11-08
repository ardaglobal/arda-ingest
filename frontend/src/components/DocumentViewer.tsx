import { FileText, ExternalLink } from 'lucide-react';

interface DocumentViewerProps {
  s3Url: string;
  filename: string;
}

export default function DocumentViewer({ s3Url, filename }: DocumentViewerProps) {
  const isPdf = filename.toLowerCase().endsWith('.pdf');
  const hasUrl = s3Url && s3Url.length > 0;

  return (
    <div className="bg-white rounded-2xl shadow-lg border border-gray-200 overflow-hidden h-full flex flex-col">
      <div className="bg-gradient-to-r from-indigo-600 to-purple-600 px-6 py-4 flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="w-10 h-10 bg-white/20 backdrop-blur-sm rounded-lg flex items-center justify-center">
            <FileText className="w-5 h-5 text-white" />
          </div>
          <div>
            <h3 className="font-semibold text-white">Document</h3>
            <p className="text-xs text-indigo-100 truncate max-w-xs">{filename}</p>
          </div>
        </div>
        {hasUrl && (
          <a
            href={s3Url}
            target="_blank"
            rel="noopener noreferrer"
            className="p-2 hover:bg-white/20 rounded-lg transition-colors"
            title="Open in new tab"
          >
            <ExternalLink className="w-5 h-5 text-white" />
          </a>
        )}
      </div>

      <div className="flex-1 relative bg-gray-50">
        {!hasUrl ? (
          <div className="flex items-center justify-center h-full">
            <div className="text-center p-8">
              <FileText className="w-16 h-16 mx-auto mb-4 text-gray-300" />
              <p className="text-gray-600 mb-2">Document URL not available</p>
              <p className="text-sm text-gray-500">The document is being processed</p>
            </div>
          </div>
        ) : isPdf ? (
          <iframe
            src={s3Url}
            className="w-full h-full border-0"
            title={filename}
          />
        ) : (
          <div className="flex items-center justify-center h-full">
            <div className="text-center p-8">
              <FileText className="w-16 h-16 mx-auto mb-4 text-gray-300" />
              <p className="text-gray-600 mb-4">Preview not available for this file type</p>
              <a
                href={s3Url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-2 px-4 py-2 bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 transition-colors"
              >
                <ExternalLink className="w-4 h-4" />
                Download Document
              </a>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
