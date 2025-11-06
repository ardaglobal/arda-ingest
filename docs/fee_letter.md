# Master File: Fee Letter

A Fee Letter is a companion document to the Credit Agreement that sets forth the specific fees payable by the Borrower to the Lenders, Administrative Agent, and/or Arranger in connection with the financing. It typically details upfront fees, commitment fees, unused fees, arrangement or structuring fees, and other transaction-related payments. The Fee Letter is often treated as a confidential side letter and may include sensitive commercial terms such as percentages, dollar amounts, and payment timing. While it is referenced in the Credit Agreement, its contents are usually excluded from public filings or summarized in generic terms.

**Why It Matters**

The Fee Letter contains the economic details that determine the lender’s compensation beyond interest income. It reflects the economics of underwriting and syndication and often provides insight into deal competitiveness and risk appetite. From a legal and operational standpoint, it is essential because it governs payment obligations that, if not met, can constitute an event of default under the Credit Agreement.

**How It’s Used**

The Fee Letter is executed concurrently with the Credit Agreement at closing and typically delivered directly to the Administrative Agent and Arranger. Its terms are operationalized by the borrower’s finance and treasury teams to ensure timely fee payments. It may be amended or supplemented during refinancings or upsizes to reflect revised economics. Internally, lenders and agents rely on Fee Letters for revenue recognition, invoicing, and compliance tracking.

**Typical Structure / Sections**

1. Recitals and References to the Credit Agreement2. Definitions (mirroring key Credit Agreement terms)3. Upfront and Arrangement Fees4. Commitment and Unused Fees5. Administrative Agent and Syndication Fees6. Payment Mechanics and Timing7. Confidentiality and Disclosure Restrictions8. Miscellaneous Provisions (governing law, notices, amendments)

**Common Language / Clause Examples**

- “In consideration of the Lenders’ commitments, the Borrower agrees to pay an upfront fee equal to one percent (1.00%) of the aggregate principal amount of the Commitments.”
- “The Borrower shall pay an unused commitment fee at a rate of 0.25% per annum on the average daily unused portion of the Commitments.”
- “All fees shall be fully earned upon execution and non-refundable.”
- “The terms of this Fee Letter are strictly confidential and shall not be disclosed except as required by law.”

**Red-Flag or Unusual Clauses**

Provisions that may require additional attention include:

- High or non-standard fee percentages relative to market norms.
- Upfront fees designated as refundable or contingent on future events.
- Undefined timing for fee payment or missing cross-reference to the Credit Agreement.
- Confidentiality clauses that prevent disclosure to auditors or regulators.
- Fee-sharing or side payment arrangements not disclosed in the Credit Agreement.

**Cross-References**

- Credit Agreement: References the Fee Letter as a separate Loan Document and governs enforceability.
- Security Agreement: Rarely cross-referenced but may define secured obligations inclusive of fee obligations.
- Legal Opinion: Confirms the enforceability of payment obligations and confidentiality provisions.
- Guaranty Agreement: Extends guarantor obligations to include fee payments.

**Core Attributes**

The table below outlines the key structured attributes typically extracted from a Fee Letter. These fields represent the economic and operational terms governing the payment of lender and arranger fees. They serve as critical metadata for deal economics, internal accounting, and AI-based document intelligence workflows.

| **Attribute** | **Description** | **Data Type** |
| --- | --- | --- |
| document id | Unique identifier for the executed fee letter. | string/uuid |
| doc hash fee letter | Hash value for document version tracking or validation. | string |
| fee type | Type of fee (e.g., upfront, OID, unused, commitment, arranger, administrative). | string |
| fee amount | Monetary value of the fee, expressed as a percentage or fixed amount. | decimal |
| currency | Currency in which the fee is payable. | string |
| payment timing | Timing or conditions for payment (e.g., at closing, quarterly in arrears). | string |
| payer party | Entity obligated to pay the fee, typically the Borrower. | string |
| payee party | Recipient of the fee (e.g., Lender, Administrative Agent, Arranger). | string |
| effective date | Date from which the fee obligations become effective. | date |
| confidentiality flag | Indicates whether the document or certain terms are subject to confidentiality restrictions. | boolean |
| governing law | Jurisdiction governing interpretation and enforcement of the fee letter. | string |
| amendment reference | Indicates if the fee letter amends or supplements an existing one. | string |
| signature block | Signature details confirming execution and binding nature. | object |

**JSON Example**

The following JSON illustrates how an intelligent document agent might interpret and structure data from a Fee Letter. This representation captures the hierarchy of fee types, payment conditions, parties, and confidentiality controls for seamless ingestion into credit administration and monitoring systems.

```json
{
  "doc_type": "Fee Letter",
  "fee_terms": {
    "document_id": "FEE-2025-001",
    "fee_type": [
      "upfront",
      "unused",
      "arranger"
    ],
    "fee_amount": {
      "upfront": "1.00%",
      "unused": "0.25%",
      "arranger": "$250,000"
    },
    "currency": "USD",
    "payment_timing": "Upfront fees due at closing; unused fees payable quarterly in arrears.",
    "payer_party": "SRAX, Inc.",
    "payee_party": [
      "ATW Opportunities Master Fund II, LP",
      "Administrative Agent"
    ],
    "effective_date": "2022-08-08",
    "confidentiality_flag": true,
    "governing_law": "Delaware",
    "amendment_reference": null,
    "signature_block": {
      "borrower_signatory": "SRAX, Inc.",
      "agent_signatory": "ATW Opportunities Master Fund II, LP"
    }
  },
  "linked_documents": [
    "Credit Agreement",
    "Guaranty Agreement"
  ],
  "escalations": [
    {
      "type": "missing_fee_schedule",
      "message": "Fee schedules or detailed calculations are not attached or referenced. Manual review required.",
      "route_to": "Finance Operations"
    },
    {
      "type": "nonstandard_fee_language",
      "message": "Fee clause language deviates from standard templates; confirm economic intent.",
      "route_to": "Legal"
    }
  ]
}
```