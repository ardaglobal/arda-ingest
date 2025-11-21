import { useState } from 'react';
import { X, Save, AlertCircle } from 'lucide-react';
import type { DealExtractionResult } from '../api/types';

interface DealFormProps {
  initialData?: DealExtractionResult | null;
  onSave: (data: DealExtractionResult) => void;
  onCancel: () => void;
}

export default function DealForm({ initialData, onSave, onCancel }: DealFormProps) {
  const [formData, setFormData] = useState<DealExtractionResult>({
    originator_name: initialData?.originator_name || '',
    principal_amount: initialData?.principal_amount || '',
    investor_name: initialData?.investor_name || '',
    borrower_name: initialData?.borrower_name || '',
    outstanding_balance: initialData?.outstanding_balance || '',
    interest_rate: initialData?.interest_rate || '',
    deal_status: initialData?.deal_status || '',
    originated_at: initialData?.originated_at || '',
    maturity_date: initialData?.maturity_date || '',
    custom_deal_id: initialData?.custom_deal_id || '',
    title: initialData?.title || '',
    description: initialData?.description || '',
    industry: initialData?.industry || '',
    asset_class: initialData?.asset_class || '',
    region: initialData?.region || '',
    risk_level: initialData?.risk_level || '',
    payment_frequency: initialData?.payment_frequency || '',
    collateral_type: initialData?.collateral_type || '',
    collateral_value: initialData?.collateral_value || '',
    ltv_ratio: initialData?.ltv_ratio || '',
    dscr: initialData?.dscr || '',
    credit_score: initialData?.credit_score || '',
    confidence: initialData?.confidence || null,
  });

  const [errors, setErrors] = useState<{ [key: string]: string }>({});

  // Validate form
  const validate = (): boolean => {
    const newErrors: { [key: string]: string } = {};

    // Required: Originator (Lender)
    if (!formData.originator_name || formData.originator_name.trim() === '') {
      newErrors.originator_name = 'Lender (Originator) is required';
    }

    // Required: Principal Amount
    if (!formData.principal_amount || formData.principal_amount.trim() === '') {
      newErrors.principal_amount = 'Principal Amount is required';
    }

    setErrors(newErrors);
    return Object.keys(newErrors).length === 0;
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (validate()) {
      onSave(formData);
    }
  };

  const updateField = (field: keyof DealExtractionResult, value: string) => {
    setFormData((prev) => ({ ...prev, [field]: value || null }));
    // Clear error for this field when user starts typing
    if (errors[field]) {
      setErrors((prev) => {
        const newErrors = { ...prev };
        delete newErrors[field];
        return newErrors;
      });
    }
  };

  return (
    <div className="fixed inset-0 z-50 overflow-y-auto bg-black bg-opacity-50 flex items-center justify-center p-4">
      <div className="bg-white rounded-2xl shadow-2xl max-w-4xl w-full max-h-[90vh] overflow-hidden flex flex-col">
        {/* Header */}
        <div className="bg-gradient-to-r from-purple-600 to-indigo-600 px-6 py-4 flex items-center justify-between">
          <div>
            <h2 className="text-xl font-bold text-white">Deal Information</h2>
            <p className="text-sm text-purple-100">
              Enter or edit the extracted deal information
            </p>
          </div>
          <button
            onClick={onCancel}
            className="p-2 hover:bg-white/20 rounded-lg transition-colors"
          >
            <X className="w-6 h-6 text-white" />
          </button>
        </div>

        {/* Required Fields Notice */}
        <div className="px-6 py-3 bg-indigo-50 border-b border-indigo-100">
          <p className="text-sm text-indigo-900 flex items-center gap-2">
            <AlertCircle className="w-4 h-4" />
            <span>
              <span className="font-semibold">Required fields:</span> Lender and Principal Amount
            </span>
          </p>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="flex-1 overflow-y-auto p-6">
          <div className="space-y-6">
            {/* Core Fields Section */}
            <div>
              <h3 className="text-lg font-semibold text-gray-900 mb-4 flex items-center gap-2">
                <span className="text-2xl">💼</span>
                Core Information
              </h3>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <FormField
                  label="Lender (Originator)"
                  value={formData.originator_name || ''}
                  onChange={(value) => updateField('originator_name', value)}
                  error={errors.originator_name}
                  required
                  placeholder="e.g., Bank of America"
                />
                <FormField
                  label="Principal Amount"
                  value={formData.principal_amount || ''}
                  onChange={(value) => updateField('principal_amount', value)}
                  error={errors.principal_amount}
                  required
                  placeholder="e.g., $1,000,000 or 1000000"
                />
                <FormField
                  label="Borrower"
                  value={formData.borrower_name || ''}
                  onChange={(value) => updateField('borrower_name', value)}
                  placeholder="e.g., ABC Corporation"
                />
                <FormField
                  label="Investor"
                  value={formData.investor_name || ''}
                  onChange={(value) => updateField('investor_name', value)}
                  placeholder="e.g., Investment Fund LLC"
                />
              </div>
            </div>

            {/* Financial Terms Section */}
            <div>
              <h3 className="text-lg font-semibold text-gray-900 mb-4 flex items-center gap-2">
                <span className="text-2xl">💰</span>
                Financial Terms
              </h3>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <FormField
                  label="Interest Rate"
                  value={formData.interest_rate || ''}
                  onChange={(value) => updateField('interest_rate', value)}
                  placeholder="e.g., 8.75% or 875 bps"
                />
                <FormField
                  label="Outstanding Balance"
                  value={formData.outstanding_balance || ''}
                  onChange={(value) => updateField('outstanding_balance', value)}
                  placeholder="e.g., $950,000"
                />
                <FormField
                  label="Origination Date"
                  value={formData.originated_at || ''}
                  onChange={(value) => updateField('originated_at', value)}
                  type="date"
                />
                <FormField
                  label="Maturity Date"
                  value={formData.maturity_date || ''}
                  onChange={(value) => updateField('maturity_date', value)}
                  type="date"
                />
                <FormField
                  label="Deal Status"
                  value={formData.deal_status || ''}
                  onChange={(value) => updateField('deal_status', value)}
                  placeholder="e.g., originated, active, closed"
                />
                <FormField
                  label="Payment Frequency"
                  value={formData.payment_frequency || ''}
                  onChange={(value) => updateField('payment_frequency', value)}
                  placeholder="e.g., monthly, quarterly"
                />
              </div>
            </div>

            {/* Metadata Section */}
            <div>
              <h3 className="text-lg font-semibold text-gray-900 mb-4 flex items-center gap-2">
                <span className="text-2xl">📋</span>
                Additional Details
              </h3>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <FormField
                  label="Custom Deal ID"
                  value={formData.custom_deal_id || ''}
                  onChange={(value) => updateField('custom_deal_id', value)}
                  placeholder="e.g., DEAL-2024-001"
                />
                <FormField
                  label="Industry"
                  value={formData.industry || ''}
                  onChange={(value) => updateField('industry', value)}
                  placeholder="e.g., Healthcare, Technology"
                />
                <FormField
                  label="Asset Class"
                  value={formData.asset_class || ''}
                  onChange={(value) => updateField('asset_class', value)}
                  placeholder="e.g., Senior Secured Loan"
                />
                <FormField
                  label="Region"
                  value={formData.region || ''}
                  onChange={(value) => updateField('region', value)}
                  placeholder="e.g., North America, Europe"
                />
                <FormField
                  label="Risk Level"
                  value={formData.risk_level || ''}
                  onChange={(value) => updateField('risk_level', value)}
                  placeholder="e.g., low, medium, high"
                />
              </div>

              <div className="mt-4">
                <FormField
                  label="Title"
                  value={formData.title || ''}
                  onChange={(value) => updateField('title', value)}
                  placeholder="Brief deal title"
                />
              </div>

              <div className="mt-4">
                <label className="block text-sm font-semibold text-gray-700 mb-2">
                  Description
                </label>
                <textarea
                  value={formData.description || ''}
                  onChange={(e) => updateField('description', e.target.value)}
                  placeholder="Detailed description of the deal"
                  rows={3}
                  className="w-full px-4 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-purple-500 focus:border-transparent resize-none"
                />
              </div>
            </div>

            {/* Collateral Section */}
            <div>
              <h3 className="text-lg font-semibold text-gray-900 mb-4 flex items-center gap-2">
                <span className="text-2xl">🏦</span>
                Collateral & Risk Metrics
              </h3>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                <FormField
                  label="Collateral Type"
                  value={formData.collateral_type || ''}
                  onChange={(value) => updateField('collateral_type', value)}
                  placeholder="e.g., Real Estate, Equipment"
                />
                <FormField
                  label="Collateral Value"
                  value={formData.collateral_value || ''}
                  onChange={(value) => updateField('collateral_value', value)}
                  placeholder="e.g., $1,500,000"
                />
                <FormField
                  label="LTV Ratio"
                  value={formData.ltv_ratio || ''}
                  onChange={(value) => updateField('ltv_ratio', value)}
                  placeholder="e.g., 75% or 0.75"
                />
                <FormField
                  label="DSCR"
                  value={formData.dscr || ''}
                  onChange={(value) => updateField('dscr', value)}
                  placeholder="e.g., 1.25"
                />
                <FormField
                  label="Credit Score"
                  value={formData.credit_score || ''}
                  onChange={(value) => updateField('credit_score', value)}
                  placeholder="e.g., 720 (300-850)"
                />
              </div>
            </div>
          </div>
        </form>

        {/* Footer */}
        <div className="px-6 py-4 bg-gray-50 border-t border-gray-200 flex items-center justify-between">
          <p className="text-sm text-gray-600">
            <span className="text-red-600">*</span> Required fields
          </p>
          <div className="flex gap-3">
            <button
              type="button"
              onClick={onCancel}
              className="px-6 py-2 border border-gray-300 rounded-lg font-semibold text-gray-700 hover:bg-gray-100 transition-colors"
            >
              Cancel
            </button>
            <button
              type="submit"
              onClick={handleSubmit}
              className="px-6 py-2 bg-gradient-to-r from-purple-600 to-indigo-600 text-white rounded-lg font-semibold hover:shadow-lg hover:shadow-purple-500/50 transition-all flex items-center gap-2"
            >
              <Save className="w-4 h-4" />
              Save Deal Info
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

// Helper component for form fields
function FormField({
  label,
  value,
  onChange,
  error,
  required = false,
  placeholder,
  type = 'text',
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  error?: string;
  required?: boolean;
  placeholder?: string;
  type?: string;
}) {
  return (
    <div>
      <label className="block text-sm font-semibold text-gray-700 mb-2">
        {label}
        {required && <span className="text-red-600 ml-1">*</span>}
      </label>
      <input
        type={type}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        placeholder={placeholder}
        className={`w-full px-4 py-2 border rounded-lg focus:ring-2 focus:ring-purple-500 focus:border-transparent ${
          error ? 'border-red-500 bg-red-50' : 'border-gray-300'
        }`}
      />
      {error && (
        <p className="text-sm text-red-600 mt-1 flex items-center gap-1">
          <AlertCircle className="w-3 h-3" />
          {error}
        </p>
      )}
    </div>
  );
}
