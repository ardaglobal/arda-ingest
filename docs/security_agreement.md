# Master File: Security Agreement

**Overview**

A Security Agreement is a core document in a secured lending transaction. It establishes a lender’s security interest in specified assets (the “Collateral”) of a borrower or guarantor as security for repayment of obligations under a Credit Agreement. It defines the scope of the collateral, how that interest is perfected (typically by UCC filings or control agreements), and the lender’s rights to enforce against those assets upon default. This document operationalizes the concept of “secured credit” by creating a legally enforceable lien.

**Why It Matters**

The Security Agreement gives lenders tangible recourse in the event of borrower default. It ensures that, if the borrower cannot pay, the lender can seize or liquidate pledged assets. It also determines lien priority among multiple creditors — a critical factor in recoveries and risk modeling. For risk analytics and document intelligence, Security Agreements identify collateral coverage, perfection mechanics, and rights hierarchy across credit facilities.

**How It’s Used**

It is executed concurrently with the Credit Agreement and other closing documents. Once signed, the lender typically files UCC-1 financing statements (or equivalent filings in other jurisdictions) to perfect the security interest. The Security Agreement remains operative throughout the loan’s life, governing ongoing rights, collateral substitutions, amendments, and enforcement in default or insolvency scenarios.

**Typical Structure / Sections**

1. Grant of Security Interest
2. Collateral Description
3. Representations and Warranties of the Grantor
4. Covenants (e.g., maintenance of collateral, insurance, further assurances)
5. Events of Default
6. Remedies upon Default
7. Perfection and Priority
8. Termination and Release of Collateral
9. Miscellaneous (governing law, notices, successors, etc.)

**Common Language / Clause Examples**

- “The Grantor hereby grants to the Secured Party a continuing security interest in all Collateral described herein.”
- “The Collateral shall include all accounts, chattel paper, instruments, inventory, and general intangibles, whether now owned or hereafter acquired.”
- “Upon the occurrence and during the continuance of an Event of Default, the Secured Party may exercise all rights of a secured party under the Uniform Commercial Code.”
- “This Agreement shall be governed by and construed in accordance with the laws of the State of New York.”

**Red-Flag or Unusual Clauses**

Examples of provisions warranting closer review include:

- Broad collateral definitions that unintentionally include excluded assets (e.g., intellectual property or licenses).
- Missing or limited perfection language (failure to specify UCC filings, deposit account control, or possession requirements).
- Weak or ambiguous remedies clauses.
- Exceptions that dilute lender rights (e.g., requiring consent to enforce or release of collateral).
- Subordination or intercreditor references not aligned with other transaction documents.

**Cross-References**

- Credit Agreement: Defines “Obligations” and references the grant of security interest.
- Guaranty Agreement: May require guarantors to pledge assets or stock interests.
- Fee Letter: Rarely cross-referenced but may include perfection-related costs.
- Legal Opinion: Confirms enforceability and perfection of security interests.

**JSON Example**

The following JSON illustrates how an intelligent document agent might structure and interpret data extracted from a Security Agreement. It represents a standardized schema suitable for ingestion into downstream systems, linking to related documents, and enabling automated risk and collateral monitoring.

```json
{
  "doc_type": "Security Agreement",
  "security_support": {
    "grantor_name": "SRAX, Inc.",
    "secured_party_name": "ATW Opportunities Master Fund II, LP",
    "collateral_scope": "All assets of the Borrower, including accounts receivable, inventory, equipment, and general intangibles.",
    "collateral_exclusions": "Excluded assets include leasehold interests and intellectual property licensed from third parties.",
    "perfection_method": "UCC filing and control agreements for deposit accounts.",
    "jurisdiction_of_perfection": "Delaware",
    "cross_collateralization_flag": true,
    "obligations_secured": "All obligations under the Credit Agreement and related Loan Documents.",
    "enforcement_rights": "Upon default, the Secured Party may take possession of the Collateral, dispose of assets, and apply proceeds to the Obligations.",
    "release_conditions": "Lien released upon full repayment of all Obligations and termination of the Credit Facility.",
    "governing_law": "Delaware",
    "u_c_c_filing_flag": true,
    "attached_exhibits": [
      "Schedule 1 – Collateral Description",
      "Exhibit A – Form of UCC-1 Financing Statement"
    ]
  },
  "linked_documents": [
    "Credit Agreement",
    "Guaranty Agreement"
  ],
  "escalations": [
    {
      "type": "missing_perfection_details",
      "message": "Perfection method or jurisdiction not clearly specified. Review collateral perfection process.",
      "route_to": "Legal"
    },
    {
      "type": "limited_collateral_scope",
      "message": "Collateral scope limited to partial assets. May reduce lender coverage.",
      "route_to": "Credit Risk"
    }
  ]
}
```

**Core Attributes**

The table below outlines the key structured attributes commonly extracted from a Security Agreement. These fields represent the essential metadata and legal concepts that define the scope, enforceability, and collateral framework of the agreement. They form the basis for both credit analysis and document intelligence automation.

| **Attribute**                | **Description**                                                                                                            | **Data Type** |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ------------- |
| grantor name                 | Legal name of the borrower or guarantor granting the security interest.                                                    | string        |
| secured party name           | Name of the lender or administrative agent receiving the security interest.                                                | string        |
| collateral scope             | Description of the assets pledged (e.g., 'all assets,' 'accounts receivable,' or 'equipment').                             | string        |
| collateral exclusions        | Assets specifically excluded from the collateral definition (e.g., 'equipment subject to liens,' 'intellectual property'). | string        |
| perfection method            | Mechanism used to perfect the lender’s interest (e.g., UCC filing, control agreement, possession).                         | string        |
| jurisdiction of perfection   | State or jurisdiction where perfection occurs.                                                                             | string        |
| cross collateralization flag | Indicates whether this agreement secures obligations under multiple facilities or related entities.                        | boolean       |
| obligations secured          | Description or reference to the obligations covered, usually tied to the Credit Agreement.                                 | string        |
| enforcement rights           | Summary of the lender’s remedies upon default (e.g., foreclosure, sale of collateral).                                     | string        |
| release conditions           | Conditions under which the lien can be released (e.g., repayment, refinancing, collateral substitution).                   | string        |
| governing law                | Governing jurisdiction for enforcement and interpretation.                                                                 | string        |
| ucc filing flag              | Whether a Uniform Commercial Code financing statement (UCC-1) is required or referenced.                                   | boolean       |
| attached exhibits            | Schedule references listing collateral items or filing details.                                                            | list          |