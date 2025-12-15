use crate::models::covenant::Covenant;
use crate::models::document_types::DocumentType;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// NuExtract extraction schema for general document analysis
///
/// This schema is designed to extract structured information from
/// various financial/legal document types before mapping to specific
/// taxonomy types.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralExtractionSchema {
    /// Document metadata and classification
    pub document_info: DocumentInfo,

    /// Key parties and entities mentioned
    pub parties: Vec<Party>,

    /// Financial terms and conditions
    pub financial_terms: Vec<FinancialTerm>,

    /// Dates and deadlines
    pub dates: Vec<DateInfo>,

    /// Responsibilities and obligations
    pub responsibilities: Vec<Responsibility>,

    /// Covenants (for credit agreements)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covenants: Vec<Covenant>,

    /// Additional unstructured extractions
    #[serde(default)]
    pub additional_fields: Value,
}

/// Template for NuExtract - empty strings indicate extraction targets
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionTemplate {
    pub document_info: DocumentInfoTemplate,
    pub parties: Vec<PartyTemplate>,
    pub financial_terms: Vec<FinancialTermTemplate>,
    pub dates: Vec<DateInfoTemplate>,
    pub responsibilities: Vec<ResponsibilityTemplate>,
    #[serde(default)]
    pub covenants: Vec<CovenantTemplate>,
}

/// Document classification and metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentInfo {
    /// Document type (e.g., "Credit Agreement", "Fee Letter", etc.)
    pub document_type: Option<String>,

    /// Document title or name
    pub title: Option<String>,

    /// Brief summary or purpose
    pub summary: Option<String>,

    /// Governing law or jurisdiction
    pub governing_law: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentInfoTemplate {
    pub document_type: String,
    pub title: String,
    pub summary: String,
    pub governing_law: String,
}

/// Party or entity information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Party {
    /// Role or type (e.g., "Borrower", "Lender", "Agent", "Guarantor")
    pub role: Option<String>,

    /// Legal name of the party
    pub name: Option<String>,

    /// Description or responsibilities
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartyTemplate {
    pub role: String,
    pub name: String,
    pub description: String,
}

/// Financial term or condition
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialTerm {
    /// Term type (e.g., "Interest Rate", "Fee", "Amount", "Margin")
    pub term_type: Option<String>,

    /// Value or amount
    pub value: Option<String>,

    /// Additional description or conditions
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialTermTemplate {
    pub term_type: String,
    pub value: String,
    pub description: String,
}

/// Date information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateInfo {
    /// Date type (e.g., "Effective Date", "Maturity Date", "Closing Date")
    pub date_type: Option<String>,

    /// Date value (ISO format preferred, but flexible)
    pub date: Option<String>,

    /// Context or description
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateInfoTemplate {
    pub date_type: String,
    pub date: String,
    pub description: String,
}

/// Responsibility or obligation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Responsibility {
    /// Party or role responsible
    pub party: Option<String>,

    /// Type of responsibility (e.g., "Primary", "Secondary", "Reporting")
    pub responsibility_type: Option<String>,

    /// Description of the responsibility
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponsibilityTemplate {
    pub party: String,
    pub responsibility_type: String,
    pub description: String,
}

/// Covenant template for extraction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CovenantTemplate {
    pub covenant_type: String,
    pub subtype: String,
    pub definition: String,
    pub test_frequency: String,
    pub requirements: Value,
    pub actions_on_breach: Vec<String>,
    pub section_reference: String,
}

/// Result from NuExtract processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionResult {
    /// Extracted structured data
    pub extraction: GeneralExtractionSchema,

    /// Section of text that was processed
    pub source_text: String,

    /// Processing metadata
    pub metadata: ExtractionMetadata,
}

/// Metadata about extraction processing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionMetadata {
    /// Model version used
    pub model_version: Option<String>,

    /// Processing time in milliseconds
    pub processing_time_ms: Option<f64>,

    /// Confidence score (if provided)
    pub confidence: Option<f64>,

    /// Any warnings or notices
    #[serde(default)]
    pub warnings: Vec<String>,
}

impl ExtractionTemplate {
    /// Create the default extraction template for NuExtract
    ///
    /// This template defines what fields NuExtract should extract.
    /// Empty strings indicate extraction targets.
    pub fn default_template() -> Self {
        Self {
            document_info: DocumentInfoTemplate {
                document_type: String::new(),
                title: String::new(),
                summary: String::new(),
                governing_law: String::new(),
            },
            parties: vec![PartyTemplate {
                role: String::new(),
                name: String::new(),
                description: String::new(),
            }],
            financial_terms: vec![FinancialTermTemplate {
                term_type: String::new(),
                value: String::new(),
                description: String::new(),
            }],
            dates: vec![DateInfoTemplate {
                date_type: String::new(),
                date: String::new(),
                description: String::new(),
            }],
            responsibilities: vec![ResponsibilityTemplate {
                party: String::new(),
                responsibility_type: String::new(),
                description: String::new(),
            }],
            covenants: vec![CovenantTemplate {
                covenant_type: String::new(),
                subtype: String::new(),
                definition: String::new(),
                test_frequency: String::new(),
                requirements: json!({}),
                actions_on_breach: vec![String::new()],
                section_reference: String::new(),
            }],
        }
    }

    /// Create a document-specific template based on document type
    ///
    /// Returns a JSON template matching the schema defined in the docs folder
    /// for the specified document type. Falls back to default_template if
    /// document type is Generic or unrecognized.
    pub fn for_document_type(doc_type: DocumentType) -> Value {
        match doc_type {
            DocumentType::CreditAgreement => {
                // Merge credit agreement template with collateral extraction
                let mut template = Self::credit_agreement_template();
                let collateral_template = Self::collateral_extraction_template();

                if let (Some(main_obj), Some(collateral_obj)) =
                    (template.as_object_mut(), collateral_template.as_object())
                {
                    // Merge collateral_package into the template
                    for (k, v) in collateral_obj {
                        main_obj.insert(k.clone(), v.clone());
                    }
                }
                template
            }
            DocumentType::FeeLetter => Self::fee_letter_template(),
            DocumentType::SecurityAgreement => {
                // Security agreements use collateral extraction template
                Self::collateral_extraction_template()
            }
            DocumentType::Guaranty => Self::guaranty_template(),
            DocumentType::Assignment => Self::assignment_template(),
            DocumentType::Participation => Self::participation_template(),
            DocumentType::LegalOpinion => Self::legal_opinion_template(),
            DocumentType::Generic => {
                let mut template = serde_json::to_value(Self::default_template()).unwrap();
                let collateral_template = Self::collateral_extraction_template();

                // Merge covenant AND collateral extraction guidance for Generic template
                if let (Some(template_obj), Some(collateral_obj)) =
                    (template.as_object_mut(), collateral_template.as_object())
                {
                    // Get the collateral context from the collateral template
                    let collateral_context = collateral_obj
                        .get("_context")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    // Combine covenant and collateral contexts
                    let combined_context = format!(
                        "Extract structured data. For COVENANTS: Extract ONLY actual covenant obligations/restrictions with consequences, NOT definitions.

Look for covenant types: Financial (ratios/thresholds), Reporting (delivery requirements), Affirmative (must-do actions), Negative (prohibitions), Operational (collateral rules), Consent (approval requirements), Performance (metrics).

For each covenant: extract complete definition text, specific subtype (e.g., 'Leverage Ratio', 'Restricted Payments'), test frequency, requirements with thresholds, and actions_on_breach.

Skip: definitions ('means', 'defined as'), tax forms, items without consequences/actions_on_breach.

---

{}",
                        collateral_context
                    );

                    // Set the combined context
                    template_obj.insert("_context".to_string(), json!(combined_context));

                    // Merge collateral_package schema into template
                    for (k, v) in collateral_obj {
                        if k != "_context" {
                            // Context already merged above
                            template_obj.insert(k.clone(), v.clone());
                        }
                    }
                }
                template
            }
        }
    }

    /// Credit Agreement extraction template
    fn credit_agreement_template() -> Value {
        json!({
            "_context": "Extract credit agreement information and covenants from the following text.

CREDIT AGREEMENT EXTRACTION:
1. borrower: Extract borrower legal name (may not always be present)
   - Look for: \"Borrower\", \"Credit Party\", \"Obligor\", \"Debtor\"
2. lender: Extract lender legal name (e.g., administrative agent, facility agent)
   - Look for: \"Lender\", \"Administrative Agent\", \"Facility Agent\", \"Collateral Agent\"
3. originator: Extract originator legal name (e.g., lead arranger, bookrunner)
   - Look for: \"Lead Arranger\", \"Bookrunner\", \"Arranger\", \"Manager\"
4. investor: Extract investor legal name (may be same as originator or different)
   - Look for: \"Investor\", \"Participant\", \"Purchaser\"
5. facility_amount: Extract as a NUMBER (remove currency symbols, convert M/B suffixes)
   - Examples: \"$100M\" → 100000000, \"$50 million\" → 50000000
6. interest_rate: Extract as STRING (e.g., \"SOFR + 250 bps\", \"Prime + 3.0%\")
7. maturity_date: Extract in ISO 8601 format (YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ)
8. covenants: Extract high-level summary only (leverage_ratio, interest_coverage)
   - Detailed covenant extraction continues separately in the covenants array below
9. events_of_default: Extract list of event types as strings
10. governing_law: Extract jurisdiction (e.g., \"New York\", \"Delaware\")
11. amendment_mechanics: Extract how amendments can be made

COVENANT TYPES TO DETECT (for detailed covenants array):

1. FINANCIAL COVENANTS - Look for:
   - Terms: \"leverage ratio\", \"consolidated leverage ratio\", \"debt to EBITDA\", \"debt / EBITDA\"
   - Terms: \"interest coverage ratio\", \"interest coverage\", \"EBITDA / interest expense\"
   - Terms: \"fixed charge coverage\", \"FCCR\", \"fixed charge coverage ratio\"
   - Terms: \"minimum liquidity\", \"minimum cash\", \"net worth\", \"tangible net worth\"
   - Terms: \"debt service coverage\", \"asset coverage ratio\", \"senior secured leverage\"
   - Structure: [Ratio Name] + [operator] + [threshold value]
   - Operators: \"greater than\", \"less than\", \"shall not exceed\", \"not to exceed\", \"to be greater than\"
   - Format: X.XX to 1.00 or X.XX:1.00

2. NEGATIVE COVENANTS - Look for:
   - Prohibition phrases: \"shall not incur\", \"will not permit\", \"shall not create\", \"may not\"
   - Terms: \"indebtedness\", \"restricted payments\", \"dividends\", \"liens\", \"asset disposition\"
   - Terms: \"merger\", \"acquisition\", \"consolidation\"
   - Structure: [Prohibition] + [action] + \"except:\" + [list of exceptions]
   - Exception markers: \"(a)\", \"(b)\", \"(c)\" or \"(i)\", \"(ii)\", \"(iii)\"

3. REPORTING COVENANTS - Look for:
   - Terms: \"financial statements\", \"compliance certificate\", \"borrowing base certificate\"
   - Terms: \"audited financial statements\", \"quarterly financial statements\"
   - Structure: [shall/must] + [deliver] + [document type] + [within X days]
   - Timeframes: \"within 45 days\", \"within 60 days\", \"within 90 days\", \"within 120 days\"

4. AFFIRMATIVE COVENANTS - Look for:
   - Obligation phrases: \"shall maintain\", \"must maintain\", \"shall keep\", \"shall preserve\"
   - Terms: \"maintain insurance\", \"pay taxes\", \"books and records\", \"corporate existence\"
   - Terms: \"inspection rights\", \"access rights\"

5. OPERATIONAL COVENANTS - Look for:
   - Terms: \"borrowing base\", \"eligible receivables\", \"concentration limit\"
   - Terms: \"appraisal\", \"cash dominion\", \"lockbox\"

6. CONSENT COVENANTS - Look for:
   - Terms: \"change of control\", \"material contracts\", \"litigation\", \"approval\", \"consent\"

7. PERFORMANCE COVENANTS - Look for:
   - Terms: \"delinquency\", \"roll rate\", \"charge-off\", \"vintage performance\", \"utilization\"

SECTION IDENTIFICATION:
- Look for: \"SECTION X.XX\", \"Section X.XX\", \"ARTICLE [Roman Numeral]\"
- Common sections: Section 6.10, Section 7.10, Section 7.13
- Headers: \"Financial Covenants\", \"Negative Covenants\", \"Affirmative Covenants\"

EXTRACTION RULES:
1. For each covenant found, extract the COMPLETE definition (not just the term)
2. Extract any threshold values, ratios, or specific requirements
3. Identify test frequency: quarterly, monthly, annually, continuous, event driven
4. Extract section reference if present
5. Look for \"except:\" followed by permitted exceptions (for negative covenants)
6. Look for \"provided that\" or \"so long as\" for conditions

VALIDATION - DO NOT extract:
- Text in Definitions sections (contains \"means\" or \"as used herein\")
- Cross-references like \"as defined in Section X.XX\" unless they're part of a covenant
- Items without imperative language: \"shall\", \"will not\", \"must\"
- Tax forms or certifications
- Template or hallucinated data

Each covenant MUST have: covenant_type, subtype, definition, and actions_on_breach filled in. If any are empty, skip it.",
            "doc_type": "",
            "credit_agreement": {
                "borrower": "",
                "lender": "",
                "originator": "",
                "investor": "",
                "facility_amount": null,
                "interest_rate": "",
                "maturity_date": "",
                "covenants": {
                    "leverage_ratio": "",
                    "interest_coverage": ""
                },
                "events_of_default": [""],
                "governing_law": "",
                "amendment_mechanics": ""
            },
            "linked_documents": [""],
            "escalations": [{
                "type": "",
                "message": "",
                "route_to": ""
            }],
            "document_id": "",
            "doc_hash_credit_agreement": "",
            "covenants": [{
                "covenant_type": "",
                "subtype": "",
                "definition": "",
                "test_frequency": "",
                "requirements": {},
                "actions_on_breach": [""],
                "section_reference": ""
            }]
        })
    }

    /// Fee Letter extraction template
    fn fee_letter_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_fee_letter": "",
            "fee_type": [""],
            "fee_amount": {},
            "currency": "",
            "payment_timing": "",
            "payer_party": [""],
            "payee_party": [""],
            "effective_date": "",
            "confidentiality_flag": null,
            "governing_law": "",
            "amendment_reference": "",
            "signature_block": {}
        })
    }

    /// Guaranty Agreement extraction template
    fn guaranty_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_guaranty": "",
            "guarantor_legal_name": "",
            "recourse_type": "",
            "coverage_scope": "",
            "liability_cap": null,
            "termination_clause": null,
            "subrogation_waiver": null,
            "governing_law": "",
            "financial_reporting_flag": null,
            "subordinated_intercompany_debt_flag": null,
            "events_of_default": [""]
        })
    }

    /// Assignment Agreement extraction template
    fn assignment_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "assignment_id": "",
            "doc_hash_assignment": "",
            "effective_date": "",
            "assignor_name": "",
            "assignee_name": "",
            "borrower_name": "",
            "administrative_agent": "",
            "credit_agreement_reference": "",
            "assigned_commitment_amount": "",
            "assigned_outstanding_amount": "",
            "purchase_price": "",
            "agent_consent_required": null,
            "borrower_consent_required": null,
            "register_update_ack": null,
            "governing_law": "",
            "signature_blocks": {}
        })
    }

    /// Participation Agreement extraction template
    fn participation_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "participation_id": "",
            "doc_hash_participation": "",
            "effective_date": "",
            "grantor_name": "",
            "participant_name": "",
            "credit_agreement_reference": "",
            "participation_percentage": "",
            "participation_amount": "",
            "governing_law": "",
            "voting_rights_clause": null,
            "payment_trust_clause": null,
            "default_notification_clause": null,
            "confidentiality_clause": null,
            "termination_conditions": ""
        })
    }

    /// Legal Opinion extraction template
    fn legal_opinion_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_legal_opinion": "",
            "law_firm_name": "",
            "opinion_date": "",
            "jurisdiction": "",
            "opinion_recipient": "",
            "opinion_scope": [""],
            "assumptions": [""],
            "qualifications": [""],
            "enforceability_opinion": null,
            "document_hash": ""
        })
    }

    /// Deal-level information extraction template
    ///
    /// Extracts high-level deal/loan metadata for creating loan tape records.
    /// This is used to extract deal information from credit agreements, loan documents,
    /// and other documents that describe a complete deal/loan.
    ///
    /// The template includes context about party role synonyms to help NuExtract
    /// identify borrowers, originators, and investors correctly across different
    /// document types (credit agreements, syndicated loans, etc.)
    pub fn deal_level_template() -> Value {
        json!({
            "_context": "Extract loan/deal information from credit agreements. Focus on the first 2-3 pages, cover page, or signature pages for party information. Look for 'Aggregate Commitments', 'Total Commitments', 'Facility Amount', or 'Credit Facility' for amounts.

PARTY IDENTIFICATION GUIDE:

BORROWER (company receiving the loan):
• Search terms: 'Borrower', 'Borrowers', 'Company', 'The Company', 'Obligor', 'Obligors', 'Debtor', 'Credit Party', 'Loan Party', 'Obligated Party', 'Parent Borrower', 'Co-Borrower', 'Subsidiary Borrower', 'Primary Borrower'
• Extract the full legal entity name including entity type (Inc., LLC, Corp., etc.)
• If multiple borrowers listed, extract the primary/parent borrower

ORIGINATOR (lender/bank providing the loan):
• Search terms: 'Administrative Agent', 'Facility Agent', 'Agent', 'Collateral Agent', 'Security Agent', 'Issuing Lender', 'Issuing Bank', 'Lead Lender', 'Initial Lender', 'Original Lender', 'Lender', 'Swingline Lender', 'Swing Line Lender', 'Fronting Lender', 'L/C Issuer', 'Letter of Credit Issuer', 'Facility Administrator', 'Loan Administrator', 'Syndication Agent', 'Documentation Agent'
• Common patterns: '[Bank Name], as Administrative Agent' or '[Bank Name] acting as Agent for the Lenders'
• PRIORITY if multiple agents: Administrative Agent > Facility Agent > Collateral Agent > Security Agent > Lead Lender > Issuing Lender > Lender
• Extract ONLY the bank/institution name, remove ALL role titles
• Note: In bilateral loans, may be listed simply as 'Lender' without agent roles

INVESTOR (arranger/capital markets role):
• Search terms: 'Lead Arranger', 'Sole Lead Arranger', 'Joint Lead Arranger', 'Co-Lead Arranger', 'Co-Arranger', 'Arranger', 'Book Runner', 'Bookrunner', 'Sole Bookrunner', 'Joint Bookrunner', 'Co-Bookrunner', 'Lead Manager', 'Manager', 'Managing Agent', 'Placement Agent', 'Underwriter', 'Initial Purchaser', 'Participating Lender', 'Mandated Lead Arranger', 'MLA'
• Common patterns: '[Firm Name], as Lead Arranger and Bookrunner' or '[Firm Name], as Sole Lead Arranger'
• Extract ONLY the company name, remove all titles
• Note: Same entity often serves as both Administrative Agent (originator) AND Lead Arranger (investor) - this is normal in syndicated loans
• If multiple arrangers listed, extract the lead/sole arranger first

EXTRACTION EXAMPLES:
Example 1: Document shows 'JPMORGAN CHASE BANK, N.A., as Administrative Agent and Collateral Agent'
→ Extract: originator_name='JPMORGAN CHASE BANK, N.A.'

Example 2: Document shows 'WELLS FARGO SECURITIES, LLC, as Sole Lead Arranger and Sole Bookrunner'
→ Extract: investor_name='WELLS FARGO SECURITIES, LLC'

Example 3: Document shows 'ACME HOLDINGS, INC., a Delaware corporation (the \"Borrower\")'
→ Extract: borrower_name='ACME HOLDINGS, INC.'

Example 4: Document shows 'BANK OF AMERICA, N.A., as Administrative Agent' and 'BOFA SECURITIES, INC., as Lead Arranger'
→ Extract: originator_name='BANK OF AMERICA, N.A.' AND investor_name='BOFA SECURITIES, INC.'

Now extract from the document below following these exact patterns:",

            "borrower_name": "Full legal name of company receiving the loan",
            "originator_name": "Bank/lender name ONLY without role titles",
            "investor_name": "Lead Arranger/Book Runner name ONLY without titles",
            "principal_amount": "Total loan amount (e.g., '$500,000,000', '500000000', '$500MM')",
            "outstanding_balance": "Current balance if different from principal",
            "interest_rate": "Rate as percentage or basis points (e.g., '5.75%', '575 bps', 'SOFR + 275')",
            "deal_status": "Current status (e.g., 'active', 'originated', 'closed')",
            "originated_at": "Loan origination or closing date (e.g., 'March 15, 2024', '2024-03-15')",
            "maturity_date": "Loan maturity or termination date (e.g., 'March 15, 2029', '2029-03-15')",
            "custom_deal_id": "Any deal reference number or ID in the document",
            "title": "Brief title (e.g., 'Senior Secured Credit Agreement')",
            "description": "Brief description of the facility type and purpose",
            "industry": "Borrower's industry (e.g., 'Healthcare', 'Technology', 'Real Estate')",
            "asset_class": "Type of loan (e.g., 'Senior Secured Loan', 'Term Loan', 'Revolving Credit')",
            "region": "Geographic region (e.g., 'United States', 'North America', 'Europe')",
            "risk_level": "Risk assessment if stated (e.g., 'low', 'medium', 'high')",
            "payment_frequency": "How often payments are due (e.g., 'monthly', 'quarterly', 'semi-annually')",
            "collateral_type": "Type of collateral securing the loan",
            "collateral_value": "Value of collateral if stated",
            "ltv_ratio": "Loan-to-value ratio as percentage (e.g., '75%', '0.75')",
            "dscr": "Debt service coverage ratio (e.g., '1.25', '1.25x')",
            "credit_score": "Credit score if mentioned (300-850 range)"
        })
    }

    /// Collateral extraction template for Security Agreements and Credit Agreements
    ///
    /// Comprehensive template for extracting collateral information including:
    /// - Pledged securities (equity and debt)
    /// - Article 9 UCC collateral categories
    /// - Perfection requirements
    /// - Borrowing base metrics
    /// - Exclusions and restrictions
    ///
    /// Uses type annotations ("verbatim-string", "number", "boolean", "date-time")
    /// instead of prompts for cleaner, more maintainable extraction.
    pub fn collateral_extraction_template() -> Value {
        json!({
            "_context": "Extract comprehensive collateral package information from security agreements, credit agreements, and pledge agreements. Focus on identifying ALL collateral types, their inclusion status, and specific terms.

COLLATERAL IDENTIFICATION PRINCIPLES:
1. Look for explicit collateral grants, pledges, and security interests
2. Check for Article 9 UCC categories (accounts, inventory, equipment, IP, etc.)
3. Identify pledged securities (equity and debt instruments)
4. Find cash collateral provisions and dominion requirements
5. Extract perfection requirements and filing jurisdictions
6. Identify borrowing base mechanics if applicable
7. Note any excluded assets or restricted collateral

EXTRACTION RULES:
- Set 'included' flags to TRUE only when collateral type is explicitly granted or pledged
- For 'description' fields, extract the exact language used to describe the collateral
- For arrays, extract all specific items mentioned (certificate numbers, excluded assets, etc.)
- Extract percentages as decimal numbers (e.g., 75% = 0.75 or 75.0)
- Use 'boolean' for yes/no determinations, 'verbatim-string' for text extraction
- Extract schedule references exactly as they appear (e.g., 'Schedule 5.1')

COLLATERAL TYPES TO DETECT:

1. PLEDGED SECURITIES:
   - Equity: Look for stock pledges, membership interests, LLC interests, partnership interests
   - Debt: Look for promissory notes, bonds, debentures, loan agreements
   - Extract: issuer/obligor names, percentages, certificate numbers, par values, maturity dates

2. ARTICLE 9 UCC COLLATERAL:
   - Accounts Receivable: 'accounts', 'receivables', 'contract rights'
   - Inventory: 'inventory', 'goods', 'merchandise' (note eligibility criteria and locations)
   - Equipment: 'equipment', 'machinery', 'fixtures'
   - Intellectual Property: patents, trademarks, copyrights, trade secrets
   - Deposit Accounts: 'deposit accounts', 'bank accounts' (note control agreements)
   - General Intangibles: 'general intangibles', 'licenses', 'permits'
   - Commercial Tort Claims: specific claims being asserted

3. CASH COLLATERAL:
   - Look for 'cash collateral', 'cash dominion', 'lockbox arrangements'
   - Extract dominion requirements, lockbox arrangements, minimum amounts

4. PERFECTION REQUIREMENTS:
   - UCC Filings: jurisdictions, filing offices
   - Control Agreements: for deposit accounts, investment property
   - Possession: for instruments, chattel paper, certificated securities
   - IP Filings: USPTO for patents/trademarks, Copyright Office

5. BORROWING BASE:
   - Advance rates: typically 80-90% for accounts, 50-70% for inventory
   - Concentration limits: single customer limits, industry limits
   - Eligibility criteria: aged receivables, inventory quality

6. EXCLUSIONS AND RESTRICTIONS:
   - Excluded assets: real property, joint ventures, foreign subsidiaries
   - Cross-collateralization: liens on multiple facilities
   - Release conditions: automatic releases, thresholds for releases

VALIDATION - DO NOT extract:
- Generic descriptions without specific grants
- Boilerplate language without actual collateral
- Items mentioned only as examples or hypotheticals
- Definitions sections unless they contain actual collateral grants

Each collateral category MUST have its 'included' field properly set. If uncertain, default to false unless explicitly granted.",
            "collateral_package": {
                "grantor_name": "verbatim-string",
                "secured_party_name": "verbatim-string",
                "agreement_date": "date-time",
                "governing_law_jurisdiction": "verbatim-string",

                "pledged_securities": {
                    "pledged_equity": [{
                        "issuer_name": "verbatim-string",
                        "equity_type": "verbatim-string",
                        "percentage_pledged": "number",
                        "certificate_numbers": ["verbatim-string"],
                        "par_value": "number",
                        "schedule_reference": "verbatim-string"
                    }],
                    "pledged_debt": [{
                        "obligor_name": "verbatim-string",
                        "principal_amount": "number",
                        "instrument_type": "verbatim-string",
                        "maturity_date": "date-time",
                        "intercompany_flag": "boolean",
                        "schedule_reference": "verbatim-string"
                    }]
                },

                "article_9_collateral": {
                    "accounts": {
                        "included": "boolean",
                        "description": "verbatim-string",
                        "eligibility_criteria": ["verbatim-string"]
                    },
                    "chattel_paper": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "documents": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "equipment": {
                        "included": "boolean",
                        "description": "verbatim-string",
                        "eligibility_criteria": ["verbatim-string"]
                    },
                    "general_intangibles": {
                        "included": "boolean",
                        "description": "verbatim-string",
                        "eligibility_criteria": ["verbatim-string"]
                    },
                    "goods": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "instruments": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "inventory": {
                        "included": "boolean",
                        "description": "verbatim-string",
                        "eligibility_criteria": ["verbatim-string"],
                        "eligible_locations": ["verbatim-string"],
                        "excluded_inventory": ["verbatim-string"]
                    },
                    "investment_property": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "books_and_records": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "fixtures": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "letter_of_credit_rights": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    },
                    "intellectual_property": {
                        "patents": {
                            "included": "boolean",
                            "registration_required": "boolean",
                            "specific_items": ["verbatim-string"]
                        },
                        "trademarks": {
                            "included": "boolean",
                            "registration_required": "boolean",
                            "specific_items": ["verbatim-string"]
                        },
                        "copyrights": {
                            "included": "boolean",
                            "registration_required": "boolean"
                        },
                        "trade_secrets": "boolean",
                        "excluded_ip": ["verbatim-string"]
                    },
                    "commercial_tort_claims": {
                        "included": "boolean",
                        "specific_claims": ["verbatim-string"]
                    },
                    "deposit_accounts": {
                        "included": "boolean",
                        "control_agreements_required": "boolean",
                        "excluded_accounts": ["verbatim-string"]
                    },
                    "proceeds": {
                        "included": "boolean",
                        "description": "verbatim-string"
                    }
                },

                "cash_collateral": {
                    "included": "boolean",
                    "cash_dominion_required": "boolean",
                    "lockbox_required": "boolean",
                    "minimum_amount": "number"
                },

                "excluded_assets": [{
                    "asset_type": "verbatim-string",
                    "exclusion_reason": "verbatim-string",
                    "description": "verbatim-string"
                }],

                "perfection_requirements": {
                    "ucc_filing_required": "boolean",
                    "ucc_filing_jurisdictions": ["verbatim-string"],
                    "control_agreements_required": "boolean",
                    "possession_required": "boolean",
                    "uspto_filing_required": "boolean",
                    "copyright_office_filing_required": "boolean"
                },

                "borrowing_base": {
                    "borrowing_base_applicable": "boolean",
                    "advance_rates": {
                        "eligible_accounts": "number",
                        "eligible_inventory": "number",
                        "equipment": "number"
                    },
                    "concentration_limits": [{
                        "limit_type": "verbatim-string",
                        "maximum_percentage": "number"
                    }]
                },

                "cross_collateralization": {
                    "applies_to_multiple_facilities": "boolean",
                    "secured_obligations_description": "verbatim-string"
                },

                "enforcement_and_release": {
                    "enforcement_rights": {
                        "foreclosure_rights": "boolean",
                        "self_help_repossession": "boolean",
                        "notification_required": "boolean",
                        "commercially_reasonable_disposition": "boolean"
                    },
                    "release_conditions": {
                        "automatic_release_on_asset_sale": "boolean",
                        "permitted_asset_dispositions_threshold": "number",
                        "release_on_full_repayment": "boolean"
                    }
                }
            }
        })
    }
}
