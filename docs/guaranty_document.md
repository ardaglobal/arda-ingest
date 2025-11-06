# Master File: Guaranty Document

**Overview**

A Guaranty Agreement is a binding contract in which one party (the Guarantor) agrees to be responsible for the obligations of another party (the Borrower) to a Lender. It serves as a credit enhancement instrument, ensuring the lender can recover its funds if the borrower defaults. The guaranty can be unconditional, limited, or capped depending on the transaction structure and the relationship between the parties.

**Why It Matters**

The guaranty establishes recourse to a third party, providing additional security to lenders and reducing credit risk. It ensures repayment beyond the borrower’s credit profile. Lenders rely on guaranties to strengthen the enforceability of repayment obligations and to increase the recovery potential in default scenarios.

**How It’s Used**

Guaranties are executed concurrently with or after the main Credit Agreement. They are referenced throughout loan monitoring, enforcement, and restructuring processes. Guaranties are particularly common in holding company or subsidiary borrower structures.

**Typical Structure / Sections**

1. Recitals and Purpose
2. Guaranty of Obligations
3. Representations and Warranties
4. Covenants and Affirmative Obligations
5. Waivers and Acknowledgements
6. Events of Default and Remedies
7. Termination and Reinstatement
8. Miscellaneous (Governing Law, Notices, Assignments, Jury Trial Waiver)

**Common Language / Clause Examples**

- "Guarantor hereby unconditionally guarantees to Lender the prompt and full payment of the Obligations..."
- "This is a guaranty of payment and not of collection..."
- "Guarantor waives any right to require Lender to first proceed against Borrower..."

**Red-Flag or Unusual Clauses**

- Potential risk points include limited or capped liability
- Conditional guaranties (e.g., of collection only)
- Early termination provisions, or lack of subrogation waivers
- Absence of explicit language confirming it is a 'guaranty of payment' may materially reduce enforceability.

**Cross-References**

- Credit Agreement: Defines the Obligations being guaranteed.
- Security Agreement: May specify collateral pledged by the Guarantor.
- Legal Opinion: Confirms enforceability of the Guaranty.
- Fee Letter: Rarely cross-referenced directly, but may appear in obligations guaranteed

**Core Attributes**

The table below defines the core attributes extracted from a Guaranty Agreement. Each field represents a key concept that determines the scope, enforceability, and risk of the guaranty. These attributes should be consistently captured across all documents to enable structured comparison, model training, and rule-based validation within the intelligence pipeline.

| **Field Name**                      | **Description**                                                                       | **Data Type**                                       | **Required** | **Sensitivity** | **Red-Flag Logic**                                         | **Normalize To**                                     | **Example**                                                              |
| ----------------------------------- | ------------------------------------------------------------------------------------- | --------------------------------------------------- | ------------ | --------------- | ---------------------------------------------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------ |
| guarantor legal name                | Legal name of the guarantor entity providing the guaranty                             | string                                              | Yes          | Medium          |                                                            | guaranty_support.guarantor_legal_name                | LD Micro, Inc.                                                           |
| guaranty type                       | Whether the guaranty is a guarantee of payment or a guarantee of collection           | enum[payment,collection,limited]                    | Yes          | High            | escalate if not 'payment'                                  | guaranty_support.recourse_type                       | payment                                                                  |
| coverage scope                      | Scope of obligations guaranteed                                                       | enum[all_obligations,capped,specific_only,carveout] | Yes          | High            | escalate if not 'all_obligations'                          | guaranty_support.coverage_scope                      | all_obligations                                                          |
| liability cap                       | Any cap or dollar limit on the guarantor's liability                                  | number/string/null                                  | Yes          | High            | escalate if cap < facility_amount                          | guaranty_support.liability_cap                       | None                                                                     |
| termination clause                  | When and how the guaranty terminates or falls away                                    | text                                                | Yes          | High            | escalate if automatic fall-away before full cash repayment | guaranty_support.termination_clause                  | Guaranty terminates only after Obligations are indefeasibly paid in full |
| subrogation waiver                  | Does guarantor waive subrogation / contribution rights until lender is repaid in full | boolean                                             | Yes          | Medium          | escalate if false                                          | guaranty_support.subrogation_waiver                  | TRUE                                                                     |
| governing law                       | Governing law of the guaranty                                                         | enum                                                | Yes          | Low             | escalate if not NY/DE/other approved                       | legal_terms.governing_law                            | Delaware                                                                 |
| financial reporting requirements    | Does guarantor agree to deliver financial statements / tax returns on request         | boolean                                             | Yes          | Medium          |                                                            | guaranty_support.financial_reporting_flag            | TRUE                                                                     |
| subordinated intercompany debt flag | Does guarantor subordinate any debts owed to it by the borrower                       | boolean                                             | Yes          | Medium          | escalate if false                                          | guaranty_support.subordinated_intercompany_debt_flag | TRUE                                                                     |
| event of default triggers           | Events that trigger guarantor default under the guaranty                              | list                                                | Yes          | High            |                                                            | guaranty_support.events_of_default                   | ['borrower_EOD','breach_by_guarantor','false_rep']                       |

**JSON Sample**

The following JSON object illustrates how an agent should normalize and represent data extracted from a Guaranty Agreement. This structured format allows programmatic linking between the guaranty, the credit agreement, and any associated security or legal opinion documents. It also includes escalation logic to highlight missing or risky clauses that require human review.

---

```json
{
  "doc_type": "Guaranty Agreement",
  "guaranty_support": {
    "guarantor_legal_name": "LD Micro, Inc.",
    "recourse_type": "payment",
    "coverage_scope": "all_obligations",
    "liability_cap": null,
    "termination_clause": "Guaranty remains in effect until all Obligations under the Credit Agreement are indefeasibly paid in full in cash and the facility is terminated.",
    "subrogation_waiver": true,
    "financial_reporting_flag": true,
    "subordinated_intercompany_debt_flag": true,
    "events_of_default": [
      "Event of Default under Credit Agreement",
      "breach_by_guarantor",
      "false_representation"
    ]
  },
  "legal_terms": {
    "governing_law": "Delaware"
  },
  "linked_documents": [
    "Credit Agreement",
    "Security Agreement"
  ],
  "escalations": [
    {
      "type": "recourse_cap",
      "message": "Guarantor liability is capped or carve-out only. Review enforceability and recovery.",
      "route_to": "Credit Risk"
    },
    {
      "type": "no_subrogation_waiver",
      "message": "Guarantor did not waive subrogation / reimbursement rights until full repayment. This may weaken lender priority.",
      "route_to": "Legal"
    }
  ]
}
```