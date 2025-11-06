# Master File: Credit Agreement

**Overview**

A Credit Agreement is the core contract governing a loan between a Borrower (the company seeking financing) and one or more Lenders (banks, funds, or institutions). It defines the key economic terms of the facility, including loan amount, interest rate, maturity, covenants, events of default, and the mechanics for borrowing, repayment, and enforcement. This is the 'spine' of a financing package. All other documents (Guaranty, Security Agreement, Fee Letter, etc.) flow from and reference it.

**Why It Matters**

The Credit Agreement sets the economic foundation for the transaction. It determines credit exposure, default triggers, and lender protections. It also provides definitions used across all other transaction documents (for example, 'Obligations,' 'Loan Documents,' 'Collateral'). It drives how risk and reporting flow through the portfolio.

**How It’s Used**

It is negotiated and executed at loan closing. It is referenced during ongoing monitoring (such as compliance certificates and amendments) and used in enforcement, restructurings, and diligence reviews.

**Typical Structure / Sections**

1. Recitals / Background
2. Definitions
3. The Loans and Commitments
4. Interest and Fees
5. Repayments, Prepayments, and Termination
6. Representations and Warranties
7. Affirmative and Negative Covenants
8. Events of Default and Remedies
9. Agency and Lender Mechanics
10. Miscellaneous (Governing Law, Notices, Amendments, etc.)

**Common Language / Clause Examples**

- "The Lenders agree to make Loans to the Borrower in an aggregate principal amount not to exceed..."
- "The Borrower shall not permit the Consolidated Leverage Ratio to exceed..."
- "Upon the occurrence and during the continuance of an Event of Default..."
- "This Agreement and the other Loan Documents shall be governed by the laws of the State of New York."

**Red-Flag or Unusual Clauses**

Examples of potential red flags include:

- Loose covenants (such as high leverage or low coverage thresholds)
- Excessive baskets or undefined terms
- Unlimited incremental capacity or 'most favored nation' exceptions
- Narrow event of default definitions (for example, missing cross-default or bankruptcy triggers)
- Weak agent rights (limited enforcement ability).

**Cross-References**

- Guaranty Agreement: defines 'Obligations' being guaranteed.
- Security Agreement: grants collateral for obligations defined here.
- Fee Letter: references fee payments due under this agreement.
- Legal Opinion: provides enforceability assurance for this document.

**Core Attributes:**

This field dictionary defines the standardized attributes extracted from Credit Agreements for structured analysis. Each field includes its description, data type, sensitivity, validation logic, and normalization mapping to support model training and schema consistency across the intelligence pipeline.

| **Field Name**      | **Description**                        | **Type** | **Required** | **Sensitivity** | **Red-Flag Logic**                               | **Normalize To**             | **Example**                             |
| ------------------- | -------------------------------------- | -------- | ------------ | --------------- | ------------------------------------------------ | ---------------------------- | --------------------------------------- |
| facility amount     | Maximum loan amount or commitment      | number   | Yes          | Medium          | flag if missing or > credit policy limit         | facility.amount              | 50,000,000                              |
| interest rate       | Interest rate or benchmark reference   | string   | Yes          | Medium          | flag if not SOFR/LIBOR + margin                  | facility.interest_rate       | SOFR + 3.25%                            |
| maturity date       | Final maturity of the facility         | date     | Yes          | Medium          | flag if < 12 months or > 7 years                 | facility.maturity_date       | 2028-06-30                              |
| covenants           | Key financial or operational covenants | object   | Yes          | High            | flag if leverage > 6x or coverage < 1.5x         | facility.covenants           | {'leverage_ratio': '≤5.0x'}             |
| events of default   | Default triggers                       | list     | Yes          | High            | flag if missing cross-default or payment default | facility.events_of_default   | ['nonpayment', 'bankruptcy']            |
| governing law       | Jurisdiction governing the agreement   | enum     | Yes          | Low             | flag if not NY/DE                                | legal_terms.governing_law    | New York                                |
| amendment mechanics | Consent thresholds for amendments      | text     | Yes          | Medium          | flag if lenders < 50% required                   | facility.amendment_mechanics | Required Lenders (≥66.67%) must consent |

**Sample JSON**

This JSON object represents the expected structured output generated by the AI extraction agent for a Credit Agreement. It serves as a canonical example of normalized contract data for downstream ingestion, validation, and compliance automation.

```json
{
  "doc_type": "Credit Agreement",
  "credit_agreement": {
    "facility_amount": 50000000,
    "interest_rate": "SOFR + 3.25%",
    "maturity_date": "2028-06-30",
    "covenants": {
      "leverage_ratio": "\u22645.0x",
      "interest_coverage": "\u22652.0x"
    },
    "events_of_default": [
      "nonpayment",
      "bankruptcy",
      "breach_of_covenant"
    ],
    "governing_law": "New York",
    "amendment_mechanics": "Required Lenders (\u226566.67%) must consent"
  },
  "linked_documents": [
    "Guaranty Agreement",
    "Security Agreement",
    "Fee Letter"
  ],
  "escalations": [
    {
      "type": "covenant_tightness",
      "message": "Leverage ratio > 6.0x, exceeds policy threshold",
      "route_to": "Credit Risk"
    }
  ]
}
```