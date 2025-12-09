/// Enhanced NuExtract template for covenant extraction
/// Use this in extraction.rs to replace or enhance existing covenant extraction template

pub const COVENANT_EXTRACTION_TEMPLATE: &str = r#"
Extract all covenants from the following credit agreement text.

COVENANT TYPES TO DETECT:

1. FINANCIAL COVENANTS - Look for:
   - Terms: "leverage ratio", "consolidated leverage ratio", "debt to EBITDA", "debt / EBITDA"
   - Terms: "interest coverage ratio", "interest coverage", "EBITDA / interest expense"
   - Terms: "fixed charge coverage", "FCCR", "fixed charge coverage ratio"
   - Terms: "minimum liquidity", "minimum cash", "net worth", "tangible net worth"
   - Terms: "debt service coverage", "asset coverage ratio", "senior secured leverage"
   - Structure: [Ratio Name] + [operator] + [threshold value]
   - Operators: "greater than", "less than", "shall not exceed", "not to exceed", "to be greater than"
   - Format: X.XX to 1.00 or X.XX:1.00

2. NEGATIVE COVENANTS - Look for:
   - Prohibition phrases: "shall not incur", "will not permit", "shall not create", "may not"
   - Terms: "indebtedness", "restricted payments", "dividends", "liens", "asset disposition"
   - Terms: "merger", "acquisition", "consolidation"
   - Structure: [Prohibition] + [action] + "except:" + [list of exceptions]
   - Exception markers: "(a)", "(b)", "(c)" or "(i)", "(ii)", "(iii)"

3. REPORTING COVENANTS - Look for:
   - Terms: "financial statements", "compliance certificate", "borrowing base certificate"
   - Terms: "audited financial statements", "quarterly financial statements"
   - Structure: [shall/must] + [deliver] + [document type] + [within X days]
   - Timeframes: "within 45 days", "within 60 days", "within 90 days", "within 120 days"

4. AFFIRMATIVE COVENANTS - Look for:
   - Obligation phrases: "shall maintain", "must maintain", "shall keep", "shall preserve"
   - Terms: "maintain insurance", "pay taxes", "books and records", "corporate existence"
   - Terms: "inspection rights", "access rights"

5. OPERATIONAL COVENANTS - Look for:
   - Terms: "borrowing base", "eligible receivables", "concentration limit"
   - Terms: "appraisal", "cash dominion", "lockbox"

6. CONSENT COVENANTS - Look for:
   - Terms: "change of control", "material contracts", "litigation", "approval", "consent"

7. PERFORMANCE COVENANTS - Look for:
   - Terms: "delinquency", "roll rate", "charge-off", "vintage performance", "utilization"

SECTION IDENTIFICATION:
- Look for: "SECTION X.XX", "Section X.XX", "ARTICLE [Roman Numeral]"
- Common sections: Section 6.10, Section 7.10, Section 7.13
- Headers: "Financial Covenants", "Negative Covenants", "Affirmative Covenants"

EXTRACTION RULES:
1. For each covenant found, extract the COMPLETE definition (not just the term)
2. Extract any threshold values, ratios, or specific requirements
3. Identify test frequency: quarterly, monthly, annually, continuous, event driven
4. Extract section reference if present
5. Look for "except:" followed by permitted exceptions (for negative covenants)
6. Look for "provided that" or "so long as" for conditions

OUTPUT FORMAT:
For each covenant, return JSON with these fields:
{
  "covenant_type": "Financial|Reporting|Affirmative|Negative|Operational|Consent|Performance",
  "subtype": "Specific type (e.g., Leverage Ratio, Restricted Payments, Compliance Certificate)",
  "definition": "Complete covenant text",
  "test_frequency": "Quarterly|Monthly|Continuous|Event Driven|etc",
  "requirements": {
    // For Financial: "max_ratio", "min_ratio", "calculation_method"
    // For Negative: "permitted_exceptions", "conditions"
    // For Reporting: "delivery_deadline_days", "required_signatory"
  },
  "actions_on_breach": ["Event of Default", "Notify Lender", etc],
  "section_reference": "Section X.XX or Article X"
}

VALIDATION:
- Ignore text in "Definitions" sections (contains "means" or "as used herein")
- Ignore cross-references like "as defined in Section X.XX" unless they're part of a covenant
- Focus on sections with headers containing "Covenant"
- Look for imperative language: "shall", "will not", "must"

TEXT TO ANALYZE:
{text}

Extract all covenants and return as JSON array.
"#;

/// Focused template for financial covenants only
pub const FINANCIAL_COVENANT_TEMPLATE: &str = r#"
Extract FINANCIAL COVENANTS from the text below.

FINANCIAL COVENANT TYPES:
1. Leverage Ratio: "leverage ratio", "debt to EBITDA", "consolidated leverage"
2. Interest Coverage Ratio: "interest coverage", "EBITDA / interest expense"
3. Fixed Charge Coverage: "FCCR", "fixed charge coverage"
4. Minimum Liquidity: "minimum liquidity", "minimum cash"
5. Net Worth: "net worth", "tangible net worth"
6. Debt Service Coverage: "debt service coverage ratio", "DSCR"
7. Asset Coverage: "asset coverage ratio"

LOOK FOR:
- Ratio name + operator ("greater than", "less than", "shall not exceed")
- Threshold value (X.XX to 1.00 or X.XX:1.00)
- Test timing ("as of the last day of each fiscal quarter", "quarterly")
- Section reference ("Section 6.10", "Section 7.10")

TEXT:
{text}

Return JSON array with: covenant_type, subtype, definition, test_frequency, requirements (with threshold values), section_reference
"#;

/// Focused template for negative covenants
pub const NEGATIVE_COVENANT_TEMPLATE: &str = r#"
Extract NEGATIVE COVENANTS from the text below.

NEGATIVE COVENANT TYPES:
1. Indebtedness Limitations: "shall not incur", "indebtedness"
2. Restricted Payments: "restricted payments", "dividends"
3. Liens: "shall not create", "liens"
4. Asset Dispositions: "asset disposition", "sell assets"
5. Mergers & Acquisitions: "merger", "acquisition", "consolidation"

LOOK FOR:
- Prohibition phrase: "shall not", "will not", "may not"
- Action being prohibited
- "except:" followed by permitted exceptions
- List markers: "(a)", "(b)", "(c)"
- Conditions: "provided that", "so long as"

TEXT:
{text}

Return JSON array with: covenant_type, subtype, definition, test_frequency, requirements (with permitted exceptions), section_reference
"#;

/// Simple keyword-based detection for section_detector.rs
pub const COVENANT_SECTION_KEYWORDS: &[&str] = &[
    // Section markers
    "ARTICLE VI",
    "ARTICLE VII",
    "ARTICLE V",
    "SECTION 6.10",
    "SECTION 7.10",
    "Section 6.10",
    "Section 7.10",

    // Header keywords
    "Negative Covenants",
    "Affirmative Covenants",
    "Financial Covenants",
    "Reporting Covenants",

    // Primary covenant terms
    "leverage ratio",
    "consolidated leverage ratio",
    "shall not incur",
    "shall not permit",
    "compliance certificate",
    "financial statements",
    "shall maintain",
];

/// Covenant type classification keywords for post-processing
pub fn classify_covenant_type(text: &str) -> Option<&'static str> {
    let text_lower = text.to_lowercase();

    // Financial covenant indicators
    if text_lower.contains("leverage")
        || text_lower.contains("coverage")
        || text_lower.contains("ebitda")
        || text_lower.contains("liquidity")
        || text_lower.contains("net worth") {
        return Some("Financial");
    }

    // Negative covenant indicators
    if (text_lower.contains("shall not") || text_lower.contains("will not"))
        && (text_lower.contains("incur")
            || text_lower.contains("create")
            || text_lower.contains("disposition")
            || text_lower.contains("merger")) {
        return Some("Negative");
    }

    // Reporting covenant indicators
    if (text_lower.contains("deliver") || text_lower.contains("shall provide"))
        && (text_lower.contains("financial statements")
            || text_lower.contains("compliance certificate")
            || text_lower.contains("certificate")) {
        return Some("Reporting");
    }

    // Affirmative covenant indicators
    if text_lower.contains("shall maintain")
        || (text_lower.contains("must maintain")
            && (text_lower.contains("insurance")
                || text_lower.contains("books")
                || text_lower.contains("existence"))) {
        return Some("Affirmative");
    }

    None
}

/// Validate that extracted text is actually a covenant (not a definition)
pub fn is_likely_covenant(text: &str) -> bool {
    let text_lower = text.to_lowercase();

    // False positive indicators - NOT covenants
    let false_positives = [
        "means",
        "as used herein",
        "for purposes of",
        "is defined",
        "shall have the meaning"
    ];

    for fp in &false_positives {
        if text_lower.contains(fp) {
            return false;
        }
    }

    // High confidence covenant indicators
    let covenant_indicators = [
        "shall not exceed",
        "shall not incur",
        "will not permit",
        "must maintain",
        "shall maintain",
        "shall deliver",
        "greater than",
        "less than",
        "except:"
    ];

    covenant_indicators.iter().any(|&ind| text_lower.contains(ind))
}

/// Extract ratio threshold from covenant text
pub fn extract_ratio_threshold(text: &str) -> Option<String> {
    // Pattern: X.XX to 1.XX or X.XX:1.XX
    let re = regex::Regex::new(r"(\d+\.\d+)\s*(to|:)\s*1\.\d+").ok()?;
    re.captures(text)
        .and_then(|caps| caps.get(0))
        .map(|m| m.as_str().to_string())
}

/// Extract section reference from covenant text
pub fn extract_section_reference(text: &str) -> Option<String> {
    let re = regex::Regex::new(r"(?i)(?:SECTION|Section)\s+(\d+\.\d+)").ok()?;
    re.captures(text)
        .and_then(|caps| caps.get(0))
        .map(|m| m.as_str().to_string())
}
"#;