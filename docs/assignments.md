# Master File: Assignments

**Overview**

An Assignment and Assumption Agreement is a contractual instrument used to transfer a lender’s rights and obligations under a Credit Agreement (the “Assigned Interest”) to another eligible financial institution or lender. This document is executed by the Assignor (the outgoing lender), the Assignee (the incoming lender), and often the Administrative Agent to record and approve the transfer. The agreement formalizes the change in ownership of loan commitments, outstanding principal, and related obligations.

**Why It Matters**

This document ensures the continuity and enforceability of the lending relationship while maintaining accurate records of who holds risk, exposure, and voting rights. From a portfolio and compliance perspective, it provides the legal mechanism for secondary loan trading and ensures that new participants become bound by the same terms as existing lenders. It also protects the Borrower and Agent from double claims or ownership disputes.

**How It’s Used**

Assignments typically occur when:

- A lender sells part of its loan position in the secondary market.
- Portfolio reallocations occur for risk management.
- Regulatory or capital adequacy reasons require lender substitution.
- An agent restructures syndicate composition.

Once executed, the Administrative Agent updates the Register of Lenders, and the Assignee gains all rights (interest payments, voting rights, etc.) on the assigned portion.

**Typical Structure / Sections**

1. Recitals: Background and intent of the assignment.
2. Assignment of Interests: Specifies the loan portions, commitment amount, and effective date.
3. Representations and Warranties: Both Assignor and Assignee confirm authority and legal capacity.
4. Payments and Acknowledgments: Details payment instructions, purchase price, and transfer fees.
5. Consent and Agent Acknowledgment: The Administrative Agent (and sometimes Borrower) formally approve the transfer.
6. Miscellaneous Provisions: Governing law, notices, execution in counterparts, etc.

**Common Language / Clause Examples**

- Assignor hereby sells and assigns to Assignee, and Assignee hereby purchases and assumes from Assignor, a percentage interest in and to all of Assignor’s rights and obligations under the Credit Agreement...
- The effective date of this Assignment shall be the date specified on the signature page hereto.
- Assignee represents that it has received a copy of the Credit Agreement and agrees to be bound by the provisions thereof.
- This Assignment and Assumption shall be governed by and construed in accordance with the laws of the State of New York.

**Red-Flag or Unusual Clauses**

- Assignments without agent consent: Some deals prohibit assignments without prior approval.
- Non-pro rata transfers: May create conflicts with pro rata sharing clauses in the Credit Agreement.
- Failure to define effective date clearly: Can lead to disputes over interest accrual and voting.
- Hidden representations: Additional borrower acknowledgments sometimes sneak in.

**Cross-References**

- Credit Agreement: Defines “Assignment and Assumption” and governs conditions to assignment.
- Guaranty and Security Agreements: These automatically extend to the Assignee’s interests.
- Register of Lenders: The agent’s official record evidencing the assignment.
- Participation Agreements: An alternative transfer structure when full legal assignment isn’t desired.

**Core Attributes**

| **Attribute**               | **Description**                                                                                 | **Data Type** |
| --------------------------- | ----------------------------------------------------------------------------------------------- | ------------- |
| assignment id               | Unique identifier for the assignment event / form.                                              | string/uuid   |
| assignor name               | Name of the outgoing lender transferring its interest.                                          | string        |
| assignee name               | Name of the incoming lender acquiring the interest.                                             | string        |
| borrower name               | Name of the borrower under the Credit Agreement.                                                | string        |
| credit agreement reference  | Reference to the underlying Credit Agreement being assigned.                                    | string        |
| assigned commitment amount  | Portion of undrawn commitments being assigned.                                                  | decimal       |
| assigned outstanding amount | Portion of funded loans / principal being assigned.                                             | decimal       |
| effective date              | Date the transfer becomes effective for voting, interest, and register purposes.                | date          |
| purchase price              | Cash consideration paid by Assignee to Assignor for the assigned interest.                      | decimal       |
| agent consent required      | Indicates whether Administrative Agent consent is required.                                     | boolean       |
| borrower consent required   | Indicates whether Borrower consent is required (except for exceptions like defaulting lenders). | boolean       |
| register update ack         | Administrative Agent acknowledgement that the Register of Lenders will be updated.              | boolean       |
| governing law               | Governing law of the Assignment and Assumption Agreement.                                       | string        |
| signature blocks            | Execution blocks for Assignor, Assignee, and Administrative Agent (and sometimes Borrower).     | object        |

**JSON Example**

```json
{
  "doc_type": "Assignment and Assumption Agreement",
  "assignment_summary": {
    "assignment_id": "A-2025-014",
    "credit_agreement_reference": "Senior Secured Revolving Credit Facility dated August 8, 2022",
    "effective_date": "2025-10-27",
    "governing_law": "New York"
  },
  "parties": {
    "assignor_name": "Original Lender LLC",
    "assignee_name": "New Lender Capital Partners LP",
    "borrower_name": "SRAX, Inc.",
    "administrative_agent": "ATW Opportunities Master Fund II, LP"
  },
  "economics": {
    "assigned_commitment_amount": 10000000.0,
    "assigned_outstanding_amount": 6500000.0,
    "purchase_price": 6500000.0
  },
  "consents": {
    "agent_consent_required": true,
    "agent_consent_received": true,
    "borrower_consent_required": true,
    "borrower_consent_received": true
  },
  "register_update_ack": true,
  "signature_blocks": {
    "assignor_exec": "Original Lender LLC \u2013 Authorized Signatory",
    "assignee_exec": "New Lender Capital Partners LP \u2013 Authorized Signatory",
    "agent_exec": "ATW Opportunities Master Fund II, LP \u2013 as Administrative Agent"
  },
  "escalations": [
    {
      "type": "missing_consent",
      "message": "Borrower consent not attached. Confirm waiver triggers (e.g. defaulting lender carve-out).",
      "route_to": "Legal"
    },
    {
      "type": "mismatch_amounts",
      "message": "Assigned amounts do not equal purchase price. Reconcile economics.",
      "route_to": "Credit Ops"
    }
  ]
}
```