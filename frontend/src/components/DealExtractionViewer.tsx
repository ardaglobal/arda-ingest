import { AlertCircle, CheckCircle2, Info } from 'lucide-react';
import type { DealExtraction } from '../api/types';

interface DealExtractionViewerProps {
  dealExtraction?: DealExtraction | null;
  dealExtractionError?: string | null;
  onEditDeal: () => void;
}

export default function DealExtractionViewer({
  dealExtraction,
  dealExtractionError,
  onEditDeal,
}: DealExtractionViewerProps) {
  // If no deal extraction was attempted, don't show anything
  if (!dealExtraction && !dealExtractionError) {
    return null;
  }

  const deal = dealExtraction?.deal;
  const hasError = !!dealExtractionError || !!dealExtraction?.extraction_error;
  const errorMessage = dealExtractionError || dealExtraction?.extraction_error;

  // Count extracted fields
  const totalFields = 23; // Total number of deal fields
  const extractedFields = deal
    ? Object.values(deal).filter(
        (value) => value !== null && value !== undefined && value !== ''
      ).length
    : 0;

  // Check if required fields are present
  const hasOriginator = deal?.originator_name && deal.originator_name.trim() !== '';
  const hasPrincipalAmount = deal?.principal_amount && deal.principal_amount.trim() !== '';
  const hasRequiredFields = hasOriginator && hasPrincipalAmount;

  return (
    <div className="bg-white rounded-2xl shadow-lg border border-gray-200 overflow-hidden">
      {/* Header */}
      <div className="bg-gradient-to-r from-purple-50 to-indigo-50 px-6 py-4 border-b border-gray-200">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 bg-gradient-to-br from-purple-600 to-indigo-600 rounded-lg flex items-center justify-center">
              <span className="text-2xl">💼</span>
            </div>
            <div>
              <h2 className="text-lg font-bold text-gray-900">Deal Information</h2>
              <p className="text-sm text-gray-600">
                {hasError
                  ? 'Extraction failed - manual entry required'
                  : extractedFields > 0
                  ? `${extractedFields}/${totalFields} fields extracted`
                  : 'No data extracted'}
              </p>
            </div>
          </div>
          <button
            onClick={onEditDeal}
            className="px-4 py-2 bg-gradient-to-r from-purple-600 to-indigo-600 text-white rounded-lg font-semibold hover:shadow-lg hover:shadow-purple-500/50 transition-all text-sm"
          >
            {deal && extractedFields > 0 ? 'Edit Deal' : 'Enter Deal Info'}
          </button>
        </div>
      </div>

      <div className="p-6 space-y-4">
        {/* Error Message */}
        {hasError && (
          <div className="flex items-start gap-3 p-4 bg-red-50 border border-red-200 rounded-xl">
            <AlertCircle className="w-5 h-5 text-red-600 flex-shrink-0 mt-0.5" />
            <div className="flex-1">
              <p className="font-semibold text-red-900 mb-1">Extraction Error</p>
              <p className="text-sm text-red-700">{errorMessage}</p>
              <p className="text-sm text-red-600 mt-2">
                Please enter the deal information manually using the "Enter Deal Info" button above.
              </p>
            </div>
          </div>
        )}

        {/* Required Fields Warning */}
        {!hasError && deal && !hasRequiredFields && (
          <div className="flex items-start gap-3 p-4 bg-orange-50 border border-orange-200 rounded-xl">
            <AlertCircle className="w-5 h-5 text-orange-600 flex-shrink-0 mt-0.5" />
            <div className="flex-1">
              <p className="font-semibold text-orange-900 mb-1">Missing Required Fields</p>
              <p className="text-sm text-orange-700">
                The following required fields are missing:
              </p>
              <ul className="text-sm text-orange-600 mt-2 list-disc list-inside">
                {!hasOriginator && <li>Lender (Originator)</li>}
                {!hasPrincipalAmount && <li>Principal Amount</li>}
              </ul>
            </div>
          </div>
        )}

        {/* Success Message */}
        {!hasError && deal && hasRequiredFields && (
          <div className="flex items-start gap-3 p-4 bg-green-50 border border-green-200 rounded-xl">
            <CheckCircle2 className="w-5 h-5 text-green-600 flex-shrink-0 mt-0.5" />
            <div className="flex-1">
              <p className="font-semibold text-green-900 mb-1">Deal Information Extracted</p>
              <p className="text-sm text-green-700">
                All required fields are present. You can review and edit the extracted data before
                confirming.
              </p>
            </div>
          </div>
        )}

        {/* Extracted Data Preview */}
        {deal && extractedFields > 0 && (
          <div className="space-y-3">
            <h3 className="font-semibold text-gray-900 flex items-center gap-2">
              <Info className="w-4 h-4" />
              Extracted Fields Preview
            </h3>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {/* Core Fields */}
              <DealField
                label="Lender (Originator)"
                value={deal.originator_name}
                required
              />
              <DealField
                label="Principal Amount"
                value={deal.principal_amount}
                required
              />
              <DealField label="Borrower" value={deal.borrower_name} />
              <DealField label="Investor" value={deal.investor_name} />

              {/* Financial Fields */}
              {deal.interest_rate && (
                <DealField label="Interest Rate" value={deal.interest_rate} />
              )}
              {deal.outstanding_balance && (
                <DealField label="Outstanding Balance" value={deal.outstanding_balance} />
              )}
              {deal.originated_at && (
                <DealField label="Origination Date" value={deal.originated_at} />
              )}
              {deal.maturity_date && (
                <DealField label="Maturity Date" value={deal.maturity_date} />
              )}

              {/* Metadata */}
              {deal.deal_status && <DealField label="Deal Status" value={deal.deal_status} />}
              {deal.industry && <DealField label="Industry" value={deal.industry} />}
              {deal.asset_class && <DealField label="Asset Class" value={deal.asset_class} />}
              {deal.region && <DealField label="Region" value={deal.region} />}
              {deal.risk_level && <DealField label="Risk Level" value={deal.risk_level} />}

              {/* Collateral */}
              {deal.collateral_type && (
                <DealField label="Collateral Type" value={deal.collateral_type} />
              )}
              {deal.collateral_value && (
                <DealField label="Collateral Value" value={deal.collateral_value} />
              )}
              {deal.ltv_ratio && <DealField label="LTV Ratio" value={deal.ltv_ratio} />}
              {deal.dscr && <DealField label="DSCR" value={deal.dscr} />}
              {deal.credit_score && <DealField label="Credit Score" value={deal.credit_score} />}
            </div>

            {/* Confidence Score */}
            {deal.confidence !== null && deal.confidence !== undefined && (
              <div className="flex items-center gap-2 text-sm text-gray-600 mt-3">
                <span className="font-medium">Extraction Confidence:</span>
                <div className="flex items-center gap-2">
                  <div className="w-32 h-2 bg-gray-200 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-gradient-to-r from-indigo-500 to-purple-500"
                      style={{ width: `${(deal.confidence || 0) * 100}%` }}
                    />
                  </div>
                  <span className="font-semibold">
                    {((deal.confidence || 0) * 100).toFixed(0)}%
                  </span>
                </div>
              </div>
            )}
          </div>
        )}

        {/* No Data Extracted */}
        {!hasError && extractedFields === 0 && (
          <div className="text-center py-8">
            <div className="inline-flex items-center justify-center w-16 h-16 bg-gray-100 rounded-full mb-4">
              <span className="text-3xl">📝</span>
            </div>
            <p className="text-gray-700 font-medium mb-2">No deal information extracted</p>
            <p className="text-sm text-gray-600">
              Click "Enter Deal Info" above to manually enter the deal details.
            </p>
          </div>
        )}
      </div>
    </div>
  );
}

// Helper component for displaying individual fields
function DealField({
  label,
  value,
  required = false,
}: {
  label: string;
  value?: string | null;
  required?: boolean;
}) {
  const hasValue = value && value.trim() !== '';

  return (
    <div
      className={`p-3 rounded-lg border ${
        hasValue
          ? 'bg-indigo-50 border-indigo-200'
          : required
          ? 'bg-red-50 border-red-200'
          : 'bg-gray-50 border-gray-200'
      }`}
    >
      <div className="flex items-center gap-2 mb-1">
        <p className="text-xs font-semibold text-gray-600">
          {label}
          {required && <span className="text-red-600 ml-1">*</span>}
        </p>
        {!hasValue && required && (
          <span className="text-xs text-red-600 font-medium">(Required)</span>
        )}
      </div>
      <p
        className={`text-sm font-medium ${
          hasValue ? 'text-gray-900' : 'text-gray-400 italic'
        }`}
      >
        {hasValue ? value : 'Not extracted'}
      </p>
    </div>
  );
}
