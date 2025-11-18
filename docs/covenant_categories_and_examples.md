# Covenant Categories, Definitions, Examples, JSON

**Financial Covenants**

Rules that require the borrower to maintain specific financial ratios, thresholds, or performance levels. These covenants ensure the borrower remains solvent and able to service debt.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Leverage Ratio* | Measures total debt relative to earnings or asset value. | Total Debt / EBITDA must be less than 4.0x |
| *Interest Coverage Ratio* | Measures ability to pay interest from earnings. | EBITDA / Interest Expense must be greater than 2.5x |
| *Fixed Charge Coverage Ratio* | Measures ability to cover fixed obligations. | FCCR must remain above 1.1x |
| *Minimum Liquidity* | Requires the borrower to hold a minimum amount of cash or revolver capacity. | Minimum liquidity of 10 million dollars at all times |
| *Net Worth Covenant* | Requires the borrower to maintain a minimum tangible net worth. | Borrower must maintain total net worth of 40 million dollars |

*JSON Example*

```jsx
{
  "covenant_type": "Financial",
  "subtype": "Leverage Ratio",
  "definition": "Total Debt divided by EBITDA must remain below a specified threshold",
  "test_frequency": "Quarterly",
  "requirements": {
    "max_leverage": 4.0,
    "calculation_method": "total_debt / ebitda"
  },
  "actions_on_breach": [
    "Notify Lender",
    "Trigger Default Waterfall",
    "Block Additional Borrowing"
  ]
}
```

**Reporting Covenants**

Obligations requiring the borrower to provide financial statements, compliance certificates, collateral schedules, and other documentation within specific timeframes.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Annual Financial Statements* | Audited yearly financials delivered within a set timeframe. | Audited annual statements within 120 days |
| *Quarterly Financial Statements* | Unaudited financials delivered quarterly. | Q statements due within 45 days |
| *Compliance Certificate* | Certificate confirming covenant compliance. | CFO must sign and deliver a compliance certificate quarterly |
| *Borrowing Base Certificate (BBC)* | Reporting of eligible receivables/inventory. | BBC due monthly with AR aging schedules |
| *Collateral Reports* | Asset inventory updates. | Weekly inventory roll-forward report |

```jsx
{
  "covenant_type": "Reporting",
  "subtype": "Compliance Certificate",
  "definition": "Borrower must deliver a compliance certificate on a recurring schedule",
  "test_frequency": "Quarterly",
  "requirements": {
    "delivery_deadline_days": 45,
    "required_signatory": "CFO"
  },
  "actions_on_breach": [
    "Notify Agent",
    "Restrict Borrowing",
    "Trigger Cure Period"
  ]
}
```

**Affirmative Covenants**

Actions the borrower must take to maintain the health of the business and protect the lender.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Maintain Insurance* | Borrower must maintain specified insurance coverage. | Maintain full hazard and business interruption insurance |
| *Pay Taxes* | Keep all taxes current. | Borrower must not have more than 60 days of tax arrears |
| *Maintain Books and Records* | Keep accurate financial records. | Must maintain GAAP compliant books |
| *Preserve Corporate Existence* | Maintain good standing and legal status. | Must retain all licenses and registrations |
| *Access Rights* | Lenders may inspect collateral and records. | Lenders may audit monthly upon notice |

```jsx
{
  "covenant_type": "Affirmative",
  "subtype": "Maintain Insurance",
  "definition": "Borrower must maintain insurance policies with minimum coverage levels",
  "test_frequency": "Continuous",
  "requirements": {
    "insurance_types": ["hazard", "business_interruption"],
    "minimum_coverage": "per credit agreement"
  },
  "actions_on_breach": [
    "Notify Lender",
    "Suspend Advances"
  ]
}
```

**Negative Covenants**

Restrictions on actions the borrower is prohibited from taking without lender approval.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Indebtedness Limitations* | Restrictions on additional borrowing. | Cannot incur more than 5 million dollars in new debt |
| *Asset Dispositions* | Limits on asset sales or transfers. | Cannot sell assets above 2 million dollars without consent |
| *Restricted Payments* | Restrictions on dividends, distributions, or buybacks. | No dividends unless FCCR exceeds 1.2x |
| *Liens* | Prohibits granting new liens on collateral. | No liens other than permitted liens |
| *Mergers and Acquisitions* | Limits on business combinations. | Any acquisition above 20 million dollars requires approval |

```jsx
{
  "covenant_type": "Negative",
  "subtype": "Restricted Payments",
  "definition": "Borrower may not pay dividends or distributions except under specific conditions",
  "test_frequency": "Continuous",
  "requirements": {
    "minimum_fccr": 1.2,
    "permitted_payments": ["tax distributions"]
  },
  "actions_on_breach": [
    "Block Payment",
    "Notify Lender",
    "Begin Default Review"
  ]
}
```

**Operational & Collateral Covenants**

Covenants that govern the collateral itself, ensuring its quality, uniqueness, and enforceability.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Borrowing Base Eligibility* | Rules defining what collateral qualifies. | Receivables older than 90 days are ineligible |
| *Concentration Limits* | Ensures diversified collateral pools. | No obligor may exceed 20 percent of the borrowing base |
| *Appraisal Requirements* | Requires regular asset appraisals. | Inventory appraisals required twice per year |
| *Cash Dominion* | Lender controls cash collections. | All cash routed to a lockbox daily |
| *No Double Pledging* | Same collateral cannot be pledged twice. | UCC filings must be updated at all times |

```jsx
{
  "covenant_type": "Operational",
  "subtype": "Borrowing Base Eligibility",
  "definition": "Only receivables meeting eligibility rules may count toward the borrowing base",
  "test_frequency": "Daily",
  "requirements": {
    "max_days_past_due": 90,
    "exclude_affiliate_receivables": true
  },
  "actions_on_breach": [
    "Recalculate Availability",
    "Reduce Borrowing Capacity",
    "Notify Agent"
  ]
}
```

**Information & Consent Covenants**

Borrower must seek approval before major corporate actions.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Change of Control* | Restrictions on ownership changes. | Acquisition by another sponsor requires approval |
| *Material Contracts* | Must notify lender of amendments or terminations. | Cannot terminate major customer contract without consent |
| *Litigation Notices* | Must disclose material legal actions. | Any litigation above 1 million dollars must be reported |

```jsx
{
  "covenant_type": "Consent",
  "subtype": "Change of Control",
  "definition": "Borrower must obtain approval before any ownership change",
  "test_frequency": "Event Driven",
  "requirements": {
    "required_notice_period_days": 30
  },
  "actions_on_breach": [
    "Trigger Event of Default",
    "Accelerate Loan"
  ]
}
```

**Performance Covenants (Asset or Portfolio Based)**

Covenants tied to asset performance, loan pool behavior, or operational metrics.

| **Subtype** | **Definition** | **Example** |
| --- | --- | --- |
| *Vintage Performance Tests* | Measures loss or delinquency over cohorts. | 90 day delinquency must remain under 4 percent |
| *Roll Rate Triggers* | Migration of loans between delinquency buckets. | Roll from 30 to 60 days past due must stay below 2 percent |
| *Charge-Off Thresholds* | Maximum allowable write offs. | Charge off rate must be under 3 percent annualized |
| *Utilization Thresholds* | For revolvers or facilities. | Borrower must maintain 40 percent utilization or incur fees |

```jsx
{
  "covenant_type": "Performance",
  "subtype": "Roll Rate Trigger",
  "definition": "Delinquency migration between buckets must remain below a specified threshold",
  "test_frequency": "Daily",
  "requirements": {
    "max_roll_rate": 0.02,
    "buckets": ["30_days_past_due", "60_days_past_due"]
  },
  "actions_on_breach": [
    "Notify Lender",
    "Pause Funding",
    "Trigger Portfolio Review"
  ]
}
```