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
            "_context": "Extract all covenants from the following credit agreement text.

COVENANT TYPES TO DETECT:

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

Each covenant MUST have: covenant_type, subtype, definition, and actions_on_breach filled in. If any are empty, skip it.",
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_credit_agreement": "",
            "facility_amount": "",
            "interest_rate": "",
            "currency": "",
            "maturity_date": "",
            "covenants": [{
                "covenant_type": "",
                "subtype": "",
                "definition": "",
                "test_frequency": "",
                "requirements": {},
                "actions_on_breach": [""],
                "section_reference": ""
            }],
            "events_of_default": [""],
            "governing_law": "",
            "amendment_mechanics": ""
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

    /// Security Agreement extraction template
    fn security_agreement_template() -> Value {
        json!({
            "doc_type": "",
            "linked_documents": [""],
            "escalations": [],
            "document_id": "",
            "doc_hash_security_agreement": "",
            "grantor_name": "",
            "secured_party_name": "",
            "collateral_scope": "",
            "collateral_exclusions": "",
            "perfection_method": "",
            "jurisdiction_of_perfection": "",
            "cross_collateralization_flag": null,
            "obligations_secured": "",
            "enforcement_rights": "",
            "release_conditions": "",
            "governing_law": "",
            "ucc_filing_flag": null,
            "attached_exhibits": [""]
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
    pub fn collateral_extraction_template() -> Value {
        json!({
            "_context": "Extract comprehensive collateral information from Security Agreement or Credit Agreement.

## CRITICAL EXTRACTION RULES

1. DOCUMENT TYPES: Extract from BOTH Security Agreements AND Credit Agreements
2. LOOK FOR PRIMARY COLLATERAL SECTIONS (exact or case-insensitive match):
   - 'Pledge of Securities', 'Article II', 'ARTICLE II', 'Pledge'
   - 'Security Interest', 'Grant of Security Interest', 'Grant of Lien'
   - 'Article III', 'ARTICLE III', 'Security Interests in Personal Property'
   - 'Article 9 Collateral', 'Collateral', 'Pledged Collateral'
   - 'Schedule 5', 'Schedule 6', 'Schedule 8' (supporting schedules)
   - 'Perfection Certificate', 'Permitted Liens'
   - 'Collateral and Guaranty Requirements', 'Excluded Assets'
3. EXTRACT ALL NESTED STRUCTURES - complete schema is required
4. KEYWORDS THAT INDICATE COLLATERAL SECTIONS:
   - Pledged Securities: 'Pledged Equity', 'stock certificates', 'equity interests', 'membership interests', 'certificated securities', 'promissory notes', 'debt securities', 'intercompany notes'
   - UCC Categories: 'all Accounts', 'all Equipment', 'all Inventory', 'all Intellectual Property', 'all General Intangibles', 'all Investment Property', 'all Proceeds'
   - Cash: 'Cash Collateral', 'deposit accounts', 'lockbox', 'control agreement', 'cash dominion'
   - Real Property: 'real property', 'Material Real Property', 'mortgage', 'deed of trust'
5. DO NOT EXTRACT covenant exceptions or permitted transaction clauses as collateral

## ENTITY IDENTIFICATION

**IMPORTANT**: Only extract entity names that appear in actual grant language. Do NOT hallucinate or create entity names from examples or templates. If no clear grantor/secured party is found in grant language, leave these fields empty.

**Grantor**: Look for the party granting the security interest in actual grant clauses containing phrases like \"hereby grants a security interest\" or \"hereby pledges and assigns\". Extract only the name that appears immediately before these phrases.

**Secured Party**: Look for the party receiving the security interest in grant clauses containing phrases like \"pledges to [BANK NAME]\" or \"grants to [BANK NAME]\". Extract only the name that appears immediately after these phrases.

**If no clear entity names are found in grant language, leave grantor_name and secured_party_name empty rather than guessing.**

## PLEDGED SECURITIES (Article II or Schedules 5/6)

**Pledged Equity**: Stock certificates, LLC interests, partnership interests
- Look for sections: 'Pledge of Stock', 'Equity Interests', 'Schedule 5'
- For EACH pledged equity item, extract:
  - issuer_name: Company whose equity is pledged
  - equity_type: 'common stock' / 'preferred stock' / 'LLC membership interest' / 'partnership interest'
  - percentage_pledged: Percentage or amount pledged (0-100)
  - certificate_numbers: Stock certificate numbers if listed
  - par_value: Par value if stated
  - schedule_reference: 'Schedule 5 to Perfection Certificate', 'Schedule A', etc.

**Pledged Debt**: Promissory notes, intercompany debt
- Look for sections: 'Pledge of Notes', 'Debt Instruments', 'Schedule 6'
- For EACH pledged debt item, extract:
  - obligor_name: Entity that owes the debt
  - principal_amount: Outstanding principal amount
  - instrument_type: 'promissory note' / 'intercompany note' / 'bond' / 'debenture'
  - maturity_date: When debt matures
  - intercompany_flag: true if debt is between affiliated entities
  - schedule_reference: Schedule where debt is listed

## ARTICLE 9 UCC COLLATERAL (Critical for Double-Pledge Detection)

**IMPORTANT**: Extract ONLY from sections that GRANT security interests, NOT from covenant exception clauses.
- CORRECT: 'The Grantor hereby grants a security interest in: (i) all Accounts; (ii) all Equipment...'
- INCORRECT: 'permitted so long as proceeds of capital contributions...' (this is a covenant exception, NOT collateral)

Look for GRANT LANGUAGE followed by ENUMERATED LISTS with these EXACT patterns:
- '(i) all Accounts' or '(a) Accounts' or '(1) Accounts'
- '(ii) all Chattel Paper'
- '(iii) all Documents'
- '(iv) all Equipment'
- '(v) all General Intangibles'
- '(vi) all Goods'
- '(vii) all Instruments'
- '(viii) all Inventory'
- '(ix) all Investment Property'
- '(x) all books and records'
- '(xi) all Fixtures'
- '(xii) all letter-of-credit rights' or 'Letter of Credit Rights'
- '(xiii) all Intellectual Property' or 'Patents, Trademarks, Copyrights'
- '(xiv) all Commercial Tort Claims'
- '(xv) all Proceeds and products of any and all of the foregoing'

**Grant language indicators**: 'hereby grants', 'hereby pledges', 'grants a security interest in', 'pledges and assigns', 'security interest in the following', 'collateral shall consist of'

**NOT COLLATERAL** (skip these):
- Covenant exceptions: 'permitted so long as', 'except for', 'other than'
- Capital transaction descriptions: 'proceeds of equity issuances', 'capital contributions', 'Qualified Equity'
- Permitted liens/indebtedness clauses: 'may incur', 'permitted indebtedness'
- Definition sections without grant language

For EACH category, extract:
- included: true if category is mentioned, false otherwise
- description: Exact text from document
- eligibility_criteria: List of eligibility requirements (e.g., 'not more than 90 days past due', 'eligible under borrowing base')

**INVENTORY** (special handling):
- eligibility_criteria: Requirements for eligible inventory
- eligible_locations: Permitted storage locations if specified
- excluded_inventory: Types of inventory excluded (e.g., 'consigned inventory', 'goods in transit')

**INTELLECTUAL PROPERTY** (detailed extraction):
- patents.included: true if patents are included
- patents.registration_required: true if must be registered
- patents.specific_items: Patent numbers if enumerated (e.g., ['US12345678', 'US87654321'])
- trademarks.included: true if trademarks included
- trademarks.registration_required: true if must be registered
- trademarks.specific_items: Trademark names/registration numbers
- copyrights.included: true if copyrights included
- copyrights.registration_required: true if must be registered
- trade_secrets: true if mentioned
- excluded_ip: List of excluded IP (e.g., 'intent-to-use trademark applications prior to filing')

**DEPOSIT ACCOUNTS**:
- included: true if deposit accounts are pledged
- control_agreements_required: true if control agreements must be executed
- excluded_accounts: Accounts excluded (e.g., 'payroll accounts', 'tax withholding accounts', 'zero balance accounts')

**COMMERCIAL TORT CLAIMS**:
- included: true if mentioned
- specific_claims: List specific claims if enumerated

## CASH COLLATERAL

Look for: 'Cash Collateral', 'Lockbox', 'Blocked Account', 'Cash Dominion'
Extract:
- included: true if cash collateral provisions exist
- cash_dominion_required: true if cash dominion event triggers control
- lockbox_required: true if lockbox required
- minimum_amount: Minimum cash collateral amount if specified

## EXCLUDED ASSETS (Critical for Accuracy)

Look for patterns:
- 'shall not include'
- 'excluding'
- 'other than'
- 'Excluded Assets'
- 'provided that the security interest shall not extend to'

For EACH exclusion, extract:
- asset_type: Type of excluded asset
- exclusion_reason: Why it's excluded
- description: Full description from document

Common exclusions:
- Intent-to-use trademark applications
- Licensed IP from third parties
- Payroll/tax deposit accounts
- Equipment subject to purchase money liens
- Margin stock
- Letter of credit rights if perfection requires consent

## PERFECTION REQUIREMENTS

**UCC Filings**:
- ucc_filing_required: true if UCC financing statements required
- ucc_filing_jurisdictions: States where filings must be made
  Look for: 'State of incorporation', 'jurisdiction of organization', state names in perfection section
  Common: New York, Delaware, Texas, California

**Control Agreements**:
- control_agreements_required: true for deposit accounts/securities accounts

**Possession**:
- possession_required: true if certificated securities require delivery

**IP Recordation**:
- uspto_filing_required: true if patents/trademarks must be recorded with USPTO
- copyright_office_filing_required: true if copyrights must be recorded

## BORROWING BASE (If Applicable)

Look for: 'Borrowing Base', 'Eligible Accounts', 'Eligible Inventory', 'Advance Rate'

Extract:
- borrowing_base_applicable: true if borrowing base formula exists
- advance_rates.eligible_accounts: Percentage advance rate (0-100)
- advance_rates.eligible_inventory: Percentage advance rate
- advance_rates.equipment: Percentage advance rate if applicable
- concentration_limits: List of limits
  - limit_type: 'single obligor' / 'industry' / 'geographic'
  - maximum_percentage: Max percentage allowed

## CROSS-COLLATERALIZATION

Extract:
- applies_to_multiple_facilities: true if collateral secures multiple credit facilities
- secured_obligations_description: Description of what obligations are secured

## ENFORCEMENT & RELEASE

**Enforcement Rights**:
- foreclosure_rights: true if secured party can foreclose
- self_help_repossession: true if allowed without judicial process
- notification_required: true if borrower notification required before sale
- commercially_reasonable_disposition: true if required

**Release Conditions**:
- automatic_release_on_asset_sale: true if collateral auto-releases upon permitted sale
- permitted_asset_dispositions_threshold: Dollar threshold for permitted sales
- release_on_full_repayment: true if collateral releases upon loan repayment

## EXTRACTION OUTPUT FORMAT

Return collateral_package as a JSON object with ALL fields from the schema.
Use null for optional fields that are not found.
Use empty arrays [] for missing list fields.
Use false for boolean fields when provision is not mentioned.

Extract ALL sections of the document that mention collateral, security interests, pledges, or UCC categories.

## CRITICAL DISAMBIGUATION: 'Proceeds' in Collateral vs Covenant Contexts

**COLLATERAL PROCEEDS** (extract this):
- Context: Appears at END of UCC collateral lists
- Pattern: '(xv) all proceeds and products of any and all of the foregoing Collateral'
- Meaning: Money/property received from selling, licensing, or disposing of the pledged collateral
- Section: Article III, Security Interest sections, enumerated UCC lists
- Example: 'all Equipment, Inventory, Accounts, and all Proceeds thereof' ✓

**COVENANT/TRANSACTION PROCEEDS** (DO NOT extract as collateral):
- Context: Appears in permitted transaction sections, negative covenants, or exceptions
- Pattern: 'proceeds of equity issuances', 'proceeds of Indebtedness', 'proceeds of capital contributions'
- Meaning: Money received from corporate actions (issuing stock, taking on debt, receiving capital)
- Section: Negative Covenants, Restricted Payments, Permitted Indebtedness sections
- Example: 'permitted so long as from proceeds of Qualified Equity issuances' ✗

**How to distinguish**:
1. Check section header - is it a 'Security Interest' section or a 'Covenant' section?
2. Look for grant language - 'hereby grants security interest in' vs 'permitted to incur'
3. Check list context - last item in UCC enumeration vs middle of exception clause
4. Look for 'of the foregoing' (collateral) vs 'of equity/indebtedness' (covenant)",

            "collateral_package": {
                "grantor_name": "",
                "secured_party_name": "",
                "agreement_date": null,
                "governing_law_jurisdiction": "",

                "pledged_securities": {
                    "pledged_equity": [{
                        "issuer_name": "",
                        "equity_type": "",
                        "percentage_pledged": null,
                        "certificate_numbers": [],
                        "par_value": null,
                        "schedule_reference": null
                    }],
                    "pledged_debt": [{
                        "obligor_name": "",
                        "principal_amount": null,
                        "instrument_type": "",
                        "maturity_date": null,
                        "intercompany_flag": false,
                        "schedule_reference": null
                    }]
                },

                "article_9_collateral": {
                    "accounts": {
                        "included": false,
                        "description": "",
                        "eligibility_criteria": []
                    },
                    "inventory": {
                        "included": false,
                        "description": "",
                        "eligibility_criteria": [],
                        "eligible_locations": [],
                        "excluded_inventory": []
                    },
                    "equipment": {
                        "included": false,
                        "description": "",
                        "eligibility_criteria": []
                    },
                    "intellectual_property": {
                        "included": false,
                        "patents": {
                            "included": false,
                            "registration_required": false,
                            "specific_items": []
                        },
                        "trademarks": {
                            "included": false,
                            "registration_required": false,
                            "specific_items": []
                        },
                        "copyrights": {
                            "included": false,
                            "registration_required": false
                        },
                        "trade_secrets": false,
                        "excluded_ip": []
                    },
                    "deposit_accounts": {
                        "included": false,
                        "control_agreements_required": false,
                        "excluded_accounts": []
                    },
                    "investment_property": false,
                    "general_intangibles": {
                        "included": false,
                        "description": "",
                        "eligibility_criteria": []
                    },
                    "chattel_paper": false,
                    "documents": false,
                    "instruments": false,
                    "letter_of_credit_rights": false,
                    "commercial_tort_claims": {
                        "included": false,
                        "specific_claims": []
                    }
                },

                "cash_collateral": {
                    "included": false,
                    "cash_dominion_required": false,
                    "lockbox_required": false,
                    "minimum_amount": null
                },

                "real_property_collateral": {
                    "included": false,
                    "properties": [{
                        "address": "",
                        "property_type": "",
                        "mortgage_required": false
                    }]
                },

                "proceeds_and_products": {
                    "included": false,
                    "description": ""
                },

                "excluded_assets": [{
                    "asset_type": "",
                    "exclusion_reason": "",
                    "description": ""
                }],

                "perfection_requirements": {
                    "ucc_filing_required": false,
                    "ucc_filing_jurisdictions": [],
                    "control_agreements_required": false,
                    "possession_required": false,
                    "intellectual_property_recordation": {
                        "uspto_filing_required": false,
                        "copyright_office_filing_required": false
                    }
                },

                "collateral_maintenance_covenants": [{
                    "covenant_type": "",
                    "requirement": "",
                    "frequency": ""
                }],

                "cross_collateralization": {
                    "applies_to_multiple_facilities": false,
                    "secured_obligations_description": ""
                },

                "enforcement_rights": {
                    "foreclosure_rights": false,
                    "self_help_repossession": false,
                    "notification_required": false,
                    "commercially_reasonable_disposition": false
                },

                "release_conditions": {
                    "automatic_release_on_asset_sale": false,
                    "permitted_asset_dispositions_threshold": null,
                    "release_on_full_repayment": false
                },

                "collateral_value_metrics": {
                    "borrowing_base_applicable": false,
                    "advance_rates": {
                        "eligible_accounts": null,
                        "eligible_inventory": null,
                        "equipment": null
                    },
                    "concentration_limits": [{
                        "limit_type": "",
                        "maximum_percentage": null
                    }]
                }
            }
        })
    }
}
