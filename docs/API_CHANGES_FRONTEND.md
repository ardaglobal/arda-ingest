# Frontend API Updates - Loan Tape Ingestion

**Last Updated:** 2025-11-25  
**Breaking Changes:** Yes (clean cut, no backward compatibility)

---

## Overview

The loan tape ingestion system has been updated to use **company names** instead of UUIDs. The backend now handles all company resolution and creation automatically, simplifying the frontend's responsibility.

---

## 🔴 Breaking Change: Field Mapping Confirmation

### Endpoint
**POST** `/api/v1/documents/field-mappings/confirm`

### What Changed

The `user_id` field is now **REQUIRED** in the request body.

### Before
```json
{
  "document_id": "550e8400-e29b-41d4-a716-446655440000",
  "decisions": [...]
}
```

### After
```json
{
  "document_id": "550e8400-e29b-41d4-a716-446655440000",
  "user_id": "user-uuid-here",  // ✅ REQUIRED
  "decisions": [...]
}
```

### Why This Change?

When CSVs are processed as loan tapes, the system needs to:
1. Validate the user is a member of the portfolio company
2. Auto-create companies if they don't exist
3. Associate the portfolio with the correct user for security

### Frontend Implementation

```typescript
interface ConfirmDocumentMappingsRequest {
  document_id: string;
  user_id: string;  // ✅ Now required
  decisions: MappingDecision[];
}

async function confirmFieldMappings(
  documentId: string,
  decisions: MappingDecision[],
  authToken: string,
  currentUser: User  // ✅ Pass current user
): Promise<void> {
  const response = await fetch('/api/v1/documents/field-mappings/confirm', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'Authorization': `Bearer ${authToken}`
    },
    body: JSON.stringify({
      document_id: documentId,
      user_id: currentUser.id,  // ✅ Must include user ID
      decisions
    })
  });

  if (!response.ok) {
    const error = await response.json();
    throw new Error(error.message || 'Failed to confirm mappings');
  }
}
```

---

## ✅ No Changes Required

The following endpoints remain unchanged:

### Document Upload
- `POST /api/v1/documents/upload`
- `POST /api/v1/documents/upload/batch`

Both already extract `user_id` from the `X-User-Id` header, so no request body changes.

### Document Status & Retrieval
- `GET /api/v1/documents/{id}/status`
- `GET /api/v1/documents/{id}/extraction`
- `GET /api/v1/documents/{id}/deal-preview`
- `POST /api/v1/documents/{id}/confirm-deal`

All continue to work as before.

---

## 📋 Updated Swagger Schema

### ConfirmDocumentMappingsRequest

```yaml
ConfirmDocumentMappingsRequest:
  type: object
  required:
    - document_id
    - user_id      # ✅ Now required
    - decisions
  properties:
    document_id:
      type: string
      format: uuid
      description: The document ID from batch upload response
      example: "550e8400-e29b-41d4-a716-446655440000"
    user_id:
      type: string
      format: uuid
      description: Authenticated user ID (REQUIRED for company validation)
      example: "660e8400-e29b-41d4-a716-446655440001"
    decisions:
      type: array
      description: Field mapping decisions
      items:
        $ref: '#/components/schemas/MappingDecision'
```

---

## 🚀 Benefits of This Change

1. **Simplified CSV Processing** - Company names extracted directly from CSV, no lookups needed
2. **Automatic Company Creation** - Server creates missing companies on-the-fly
3. **Enhanced Security** - User-company association validated on server side
4. **Cleaner Code** - No lingering optional fields or backward compatibility code
5. **Future-Proof** - Aligns with new loan tape bulk upload API

---

## 📝 Migration Checklist for Frontend

- [ ] Update `ConfirmDocumentMappingsRequest` interface to include required `user_id`
- [ ] Pass `currentUser.id` in all field mapping confirmation calls
- [ ] Update API documentation/Swagger specs
- [ ] Test with CSV uploads containing company names
- [ ] Verify error handling for 403 Forbidden (user not member of company)

---

## 🧪 Testing Notes

### Test with ARDA Format CSV

Your CSV format is now fully supported:

```csv
originator_name,investor_name,borrower_name,principal_amount,outstanding_balance,interest_rate_bps,...
Global Healthcare Inc #1,Matt Investor Corp,,889347990,729265351.80,575,...
```

The system:
- ✅ Auto-detects ARDA format
- ✅ Validates all 25 rows
- ✅ Extracts company names
- ✅ Passes to server for company resolution
- ✅ Creates deals with proper company associations

### Backend Test Results

```
✓ Parsed CSV: 1 sheets, 25 total rows
✓ Detected format: Arda - ARDA database format
✓ Validation: 0 errors, 0 warnings
✓ Transformed 25 records with company names:
  - Originator: Global Healthcare Inc #1
  - Investor: Matt Investor Corp
  - All fields extracted correctly
```

---

## ❓ Questions?

Contact the backend team if you need:
- Example request/response payloads
- Error handling scenarios
- Testing data or mock servers
- Clarification on company name formats

---

**Status:** ✅ Ready for frontend integration  
**Priority:** High - Required for loan tape CSV uploads  
**Deployment:** Backend changes deployed, frontend changes required

