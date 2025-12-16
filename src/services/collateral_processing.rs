//! Collateral and covenant processing services
//!
//! This module contains three related services for processing collateral
//! and covenant data extracted from documents

use crate::models::collateral::{CollateralPackage, PledgedDebt, PledgedEquity};
use crate::models::collateral_item::CollateralItem;
use strsim::jaro_winkler;
use tracing::{debug, info, warn};

// ============================================================================
// ENTITY MATCHING
// ============================================================================


/// Result of entity name normalization
#[derive(Debug, Clone)]
pub struct EntityMatch {
    pub normalized_name: String,
    pub confidence: f64,
    pub match_method: String,
}

pub struct CollateralEntityMatcher;

impl CollateralEntityMatcher {
    /// Match and normalize entity name
    ///
    /// Extracts core entity name by removing titles and roles.
    /// Examples:
    /// - "JPMorgan Chase Bank, N.A., as Administrative Agent" → "JPMorgan Chase Bank, N.A."
    /// - "XPEL, Inc. (the \"Borrower\")" → "XPEL, Inc."
    ///
    /// # Arguments
    /// * `entity_name` - Entity name extracted from document
    /// * `entity_type` - Type hint: "grantor" or "secured_party"
    ///
    /// # Returns
    /// EntityMatch with normalized name and confidence score
    pub fn match_entity(entity_name: &str, entity_type: &str) -> EntityMatch {
        debug!(
            "Normalizing entity name: '{}' (type: {})",
            entity_name, entity_type
        );

        let normalized = Self::normalize_text(entity_name);
        let core_name = Self::extract_core_name(&normalized, entity_type);

        // Calculate confidence based on whether title was successfully removed
        let confidence = if core_name != normalized {
            0.95 // High confidence - title/role was detected and removed
        } else {
            0.75 // Medium confidence - no title found, using direct name
        };

        let match_method = if confidence > 0.90 {
            "title_extraction"
        } else {
            "direct"
        };

        info!(
            "Normalized entity: '{}' → '{}' (confidence: {:.2}, method: {})",
            entity_name, core_name, confidence, match_method
        );

        EntityMatch {
            normalized_name: core_name,
            confidence,
            match_method: match_method.to_string(),
        }
    }

    /// Extract core entity name by removing titles and roles
    fn extract_core_name(text: &str, _entity_type: &str) -> String {
        let mut cleaned = text.to_string();

        // Remove secured party titles (case-insensitive)
        let secured_party_titles = [
            ", as administrative agent",
            ", as collateral agent",
            ", as security agent",
            ", as facility agent",
            ", as lender",
            ", as the administrative agent",
            ", as the collateral agent",
            ", acting as administrative agent",
            ", in its capacity as administrative agent",
        ];

        for title in &secured_party_titles {
            cleaned = cleaned.replace(title, "");
        }

        // Remove grantor/borrower designations (case-insensitive)
        let grantor_designations = [
            " (the \"borrower\")",
            " (\"borrower\")",
            " (borrower)",
            " (the \"grantor\")",
            " (\"grantor\")",
            " (grantor)",
            " (the \"pledgor\")",
            " (\"pledgor\")",
            " (pledgor)",
            " (the \"obligor\")",
            " (\"obligor\")",
            " (obligor)",
            " (the \"company\")",
            " (\"company\")",
            ", the borrower",
            ", a borrower",
            ", the grantor",
            ", a grantor",
        ];

        for designation in &grantor_designations {
            cleaned = cleaned.replace(designation, "");
        }

        // Trim and normalize whitespace
        cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

        cleaned.trim().to_string()
    }

    /// Normalize text for comparison (lowercase, trim, collapse whitespace)
    fn normalize_text(text: &str) -> String {
        text.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}


// ============================================================================
// COVENANT MATCHING
// ============================================================================


/// Predefined covenant subtypes from covenant_categories_and_examples.md
/// Grouped by covenant type for validation and context
pub const COVENANT_SUBTYPES: &[(&str, &str)] = &[
    // Financial (5)
    ("Financial", "Leverage Ratio"),
    ("Financial", "Interest Coverage Ratio"),
    ("Financial", "Fixed Charge Coverage Ratio"),
    ("Financial", "Minimum Liquidity"),
    ("Financial", "Net Worth Covenant"),
    // Reporting (5)
    ("Reporting", "Annual Financial Statements"),
    ("Reporting", "Quarterly Financial Statements"),
    ("Reporting", "Compliance Certificate"),
    ("Reporting", "Borrowing Base Certificate"),
    ("Reporting", "Collateral Reports"),
    // Affirmative (5)
    ("Affirmative", "Maintain Insurance"),
    ("Affirmative", "Pay Taxes"),
    ("Affirmative", "Maintain Books and Records"),
    ("Affirmative", "Preserve Corporate Existence"),
    ("Affirmative", "Access Rights"),
    // Negative (5)
    ("Negative", "Indebtedness Limitations"),
    ("Negative", "Asset Dispositions"),
    ("Negative", "Restricted Payments"),
    ("Negative", "Liens"),
    ("Negative", "Mergers and Acquisitions"),
    // Operational (5)
    ("Operational", "Borrowing Base Eligibility"),
    ("Operational", "Concentration Limits"),
    ("Operational", "Appraisal Requirements"),
    ("Operational", "Cash Dominion"),
    ("Operational", "No Double Pledging"),
    // Consent (3)
    ("Consent", "Change of Control"),
    ("Consent", "Material Contracts"),
    ("Consent", "Litigation Notices"),
    // Performance (4)
    ("Performance", "Vintage Performance Tests"),
    ("Performance", "Roll Rate Triggers"),
    ("Performance", "Charge-Off Thresholds"),
    ("Performance", "Utilization Thresholds"),
];

/// Match quality threshold levels
pub const EXACT_MATCH_THRESHOLD: f64 = 1.0;
pub const HIGH_CONFIDENCE_THRESHOLD: f64 = 0.90;
pub const MEDIUM_CONFIDENCE_THRESHOLD: f64 = 0.75;

/// Result of fuzzy matching a covenant subtype
#[derive(Debug, Clone)]
pub struct CovenantMatch {
    pub matched_subtype: String,
    pub confidence_score: f64,
    pub match_method: String,
    pub requires_review: bool,
}

/// Service for matching covenant subtypes against predefined categories
pub struct CovenantMatcher;

impl CovenantMatcher {
    /// Match a covenant subtype against predefined categories
    ///
    /// Uses Jaro-Winkler algorithm for fuzzy string matching.
    /// Optimized to only compare against subtypes of the same covenant type.
    ///
    /// # Arguments
    /// * `extracted_subtype` - Subtype extracted from document
    /// * `covenant_type` - Covenant type for category filtering
    ///
    /// # Returns
    /// CovenantMatch with best match and confidence score
    pub fn match_subtype(extracted_subtype: &str, covenant_type: &str) -> CovenantMatch {
        let normalized_input = Self::normalize_text(extracted_subtype);
        let type_lower = covenant_type.to_lowercase();

        debug!(
            "Matching covenant subtype: '{}' (type: {})",
            extracted_subtype, covenant_type
        );

        // OPTIMIZATION: Filter to only subtypes matching the covenant type (reduces from 32 to ~5-7 comparisons)
        let matching_subtypes: Vec<&(&str, &str)> = COVENANT_SUBTYPES
            .iter()
            .filter(|(category, _)| category.to_lowercase() == type_lower)
            .collect();

        // Fallback to all subtypes if no type-specific matches found
        let subtypes_to_check: Vec<&(&str, &str)> = if matching_subtypes.is_empty() {
            debug!(
                "No subtypes found for type '{}', checking all subtypes",
                covenant_type
            );
            COVENANT_SUBTYPES.iter().collect()
        } else {
            debug!(
                "Checking {} subtypes for type '{}'",
                matching_subtypes.len(),
                covenant_type
            );
            matching_subtypes
        };

        // First pass: exact match (case-insensitive) - early exit for performance
        for (_, subtype) in &subtypes_to_check {
            let normalized_subtype = Self::normalize_text(subtype);
            if normalized_input == normalized_subtype {
                info!(
                    "Exact match found: '{}' -> '{}'",
                    extracted_subtype, subtype
                );
                return CovenantMatch {
                    matched_subtype: subtype.to_string(),
                    confidence_score: EXACT_MATCH_THRESHOLD,
                    match_method: "exact".to_string(),
                    requires_review: false,
                };
            }
        }

        // Second pass: fuzzy matching (only against filtered subtypes)
        let mut best_match: Option<(&str, f64)> = None;

        for (_, subtype) in &subtypes_to_check {
            let normalized_subtype = Self::normalize_text(subtype);

            // Calculate Jaro-Winkler similarity
            let score = jaro_winkler(&normalized_input, &normalized_subtype);

            debug!(
                "  '{}' vs '{}': score={:.3}",
                extracted_subtype, subtype, score
            );

            if best_match.is_none() || score > best_match.unwrap().1 {
                best_match = Some((subtype, score));
            }
        }

        match best_match {
            Some((subtype, score)) => {
                let requires_review = score < HIGH_CONFIDENCE_THRESHOLD;
                let match_method = if score >= HIGH_CONFIDENCE_THRESHOLD {
                    "fuzzy_high"
                } else if score >= MEDIUM_CONFIDENCE_THRESHOLD {
                    "fuzzy_medium"
                } else {
                    "fuzzy_low"
                };

                info!(
                    "Fuzzy match: '{}' -> '{}' (score: {:.3}, method: {})",
                    extracted_subtype, subtype, score, match_method
                );

                if requires_review {
                    warn!(
                        "Low confidence match requires review: '{}' -> '{}' ({:.3})",
                        extracted_subtype, subtype, score
                    );
                }

                CovenantMatch {
                    matched_subtype: subtype.to_string(),
                    confidence_score: score,
                    match_method: match_method.to_string(),
                    requires_review,
                }
            }
            None => {
                warn!(
                    "No match found for covenant subtype: '{}'",
                    extracted_subtype
                );
                CovenantMatch {
                    matched_subtype: extracted_subtype.to_string(),
                    confidence_score: 0.0,
                    match_method: "no_match".to_string(),
                    requires_review: true,
                }
            }
        }
    }

    /// Normalize text for comparison (lowercase, trim, collapse whitespace)
    fn normalize_text(text: &str) -> String {
        text.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Get all subtypes for a given covenant type
    #[cfg(test)]
    pub fn get_subtypes_for_type(covenant_type: &str) -> Vec<String> {
        let type_lower = covenant_type.to_lowercase();
        COVENANT_SUBTYPES
            .iter()
            .filter(|(category, _)| category.to_lowercase() == type_lower)
            .map(|(_, subtype)| subtype.to_string())
            .collect()
    }
}


// ============================================================================
// COLLATERAL ITEM EXTRACTION
// ============================================================================


/// Service for extracting individual collateral items from collateral packages
///
/// This service takes a collateral package (which contains structured collateral data)
/// and extracts individual collateral items that can be used for double pledge detection.
/// Each item includes Name, Address, Type, and Description fields as required.
pub struct CollateralItemExtractor;

impl CollateralItemExtractor {
    /// Extract individual collateral items from a collateral package
    ///
    /// Focuses on creating items with Name/Address/Type/Description for double pledge detection.
    /// Only creates items when there's actual collateral data to work with.
    ///
    /// # Arguments
    /// * `document_id` - Source document UUID
    /// * `user_id` - Document owner ID
    /// * `grantor_name` - Normalized grantor name (may be empty if not found)
    /// * `secured_party_name` - Normalized secured party name (may be empty if not found)
    /// * `collateral_package` - The parsed collateral package
    ///
    /// # Returns
    /// Vector of individual collateral items
    pub fn extract_items(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        collateral_package: &CollateralPackage,
    ) -> Vec<CollateralItem> {
        let mut items = Vec::new();

        info!(
            "Extracting collateral items for document {} (grantor: {}, secured_party: {})",
            document_id, grantor_name, secured_party_name
        );

        // Only proceed if we have some form of collateral data
        let has_any_collateral = collateral_package.pledged_securities.is_some()
            || collateral_package.article_9_collateral.accounts.included
            || collateral_package.article_9_collateral.inventory.included
            || collateral_package.article_9_collateral.equipment.included
            || collateral_package
                .article_9_collateral
                .intellectual_property
                .included
            || collateral_package
                .article_9_collateral
                .investment_property
                .included
            || collateral_package
                .cash_collateral
                .as_ref()
                .map(|cc| cc.included)
                .unwrap_or(false)
            || collateral_package
                .real_property_collateral
                .as_ref()
                .map(|rp| rp.included)
                .unwrap_or(false)
            || collateral_package
                .proceeds_and_products
                .as_ref()
                .map(|pp| pp.included)
                .unwrap_or(false);

        if !has_any_collateral {
            info!("No collateral data found in package, skipping item extraction");
            return items;
        }

        // Extract pledged securities (equity)
        if let Some(pledged_securities) = &collateral_package.pledged_securities {
            // Only extract if there are actual equity items with issuer names
            for equity in &pledged_securities.pledged_equity {
                if equity.issuer_name.is_some()
                    && !equity.issuer_name.as_ref().unwrap().trim().is_empty()
                {
                    if let Some(item) = Self::extract_pledged_equity_item(
                        document_id,
                        user_id,
                        grantor_name,
                        secured_party_name,
                        equity,
                    ) {
                        items.push(item);
                    }
                }
            }

            // Extract pledged securities (debt) - only if there are actual debt items with obligor names
            for debt in &pledged_securities.pledged_debt {
                if debt.obligor_name.is_some()
                    && !debt.obligor_name.as_ref().unwrap().trim().is_empty()
                {
                    if let Some(item) = Self::extract_pledged_debt_item(
                        document_id,
                        user_id,
                        grantor_name,
                        secured_party_name,
                        debt,
                    ) {
                        items.push(item);
                    }
                }
            }
        }

        // Extract Article 9 collateral categories
        items.extend(Self::extract_article_9_items(
            document_id,
            user_id,
            grantor_name,
            secured_party_name,
            &collateral_package.article_9_collateral,
        ));

        // Extract cash collateral
        if let Some(cash_collateral) = &collateral_package.cash_collateral {
            if cash_collateral.included {
                if let Some(item) = Self::extract_cash_collateral_item(
                    document_id,
                    user_id,
                    grantor_name,
                    secured_party_name,
                    cash_collateral,
                ) {
                    items.push(item);
                }
            }
        }

        // Extract real property collateral
        if let Some(real_property) = &collateral_package.real_property_collateral {
            if real_property.included {
                for property in &real_property.properties {
                    if let Some(item) = Self::extract_real_property_item(
                        document_id,
                        user_id,
                        grantor_name,
                        secured_party_name,
                        property,
                    ) {
                        items.push(item);
                    }
                }
            }
        }

        // Extract proceeds and products
        if let Some(proceeds_and_products) = &collateral_package.proceeds_and_products {
            if proceeds_and_products.included {
                if let Some(item) = Self::extract_proceeds_item(
                    document_id,
                    user_id,
                    grantor_name,
                    secured_party_name,
                    proceeds_and_products,
                ) {
                    items.push(item);
                }
            }
        }

        // Extract excluded assets
        if let Some(excluded_assets) = &collateral_package.excluded_assets {
            for excluded_asset in excluded_assets {
                // Only create items for excluded assets that have at least an asset_type or description
                if excluded_asset.asset_type.is_some() || excluded_asset.description.is_some() {
                    if let Some(item) = Self::extract_excluded_asset_item(
                        document_id,
                        user_id,
                        grantor_name,
                        secured_party_name,
                        excluded_asset,
                    ) {
                        items.push(item);
                    }
                }
            }
        }

        info!(
            "Extracted {} collateral items from document {}",
            items.len(),
            document_id
        );

        items
    }

    /// Extract pledged equity item
    fn extract_pledged_equity_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        equity: &PledgedEquity,
    ) -> Option<CollateralItem> {
        let issuer_name = equity.issuer_name.as_deref()?;
        if issuer_name.trim().is_empty() {
            return None;
        }

        let equity_type = equity.equity_type.as_deref().unwrap_or("equity");

        // Create name for fuzzy matching (e.g., "Banana Corp Equity")
        let name = format!("{} {}", issuer_name, Self::capitalize_first(equity_type));

        // Create description with all available details
        let mut description_parts = Vec::new();

        if let Some(percentage) = equity.percentage_pledged {
            description_parts.push(format!("{:.1}% pledged", percentage));
        } else {
            description_parts.push("Pledged".to_string());
        }

        description_parts.push(format!("{} of {}", equity_type, issuer_name));

        if !equity.certificate_numbers.is_empty() {
            description_parts.push(format!(
                "Certificate(s): {}",
                equity.certificate_numbers.join(", ")
            ));
        }

        if let Some(par_value) = equity.par_value {
            description_parts.push(format!("Par value: ${:.2}", par_value));
        }

        if let Some(schedule_ref) = &equity.schedule_reference {
            description_parts.push(format!("Reference: {}", schedule_ref));
        }

        let description = description_parts.join(" - ");

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "pledged_equity".to_string(),
                description,
            )
            // Equity doesn't typically have addresses
            .with_metadata(serde_json::json!({
                "issuer_name": equity.issuer_name,
                "equity_type": equity.equity_type,
                "percentage_pledged": equity.percentage_pledged,
                "certificate_numbers": equity.certificate_numbers,
                "par_value": equity.par_value,
                "schedule_reference": equity.schedule_reference
            })),
        )
    }

    /// Extract pledged debt item
    fn extract_pledged_debt_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        debt: &PledgedDebt,
    ) -> Option<CollateralItem> {
        let obligor_name = debt.obligor_name.as_deref()?;
        if obligor_name.trim().is_empty() {
            return None;
        }

        let instrument_type = debt.instrument_type.as_deref().unwrap_or("debt instrument");

        // Create name for fuzzy matching (e.g., "Dunkin' Donuts Franchising LLC Note")
        let name = format!(
            "{} {}",
            obligor_name,
            Self::format_instrument_type(instrument_type)
        );

        // Create description with all available details
        let mut description_parts = Vec::new();
        description_parts.push(format!("{} from {}", instrument_type, obligor_name));

        if let Some(amount) = debt.principal_amount {
            description_parts.push(format!("Principal: ${:.2}", amount));
        }

        if let Some(maturity) = &debt.maturity_date {
            description_parts.push(format!("Maturity: {}", maturity));
        }

        if debt.intercompany_flag {
            description_parts.push("Intercompany".to_string());
        }

        if let Some(schedule_ref) = &debt.schedule_reference {
            description_parts.push(format!("Reference: {}", schedule_ref));
        }

        let description = description_parts.join(" - ");

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "pledged_debt".to_string(),
                description,
            )
            // Debt instruments don't typically have addresses
            .with_metadata(serde_json::json!({
                "obligor_name": debt.obligor_name,
                "instrument_type": debt.instrument_type,
                "principal_amount": debt.principal_amount,
                "maturity_date": debt.maturity_date,
                "intercompany_flag": debt.intercompany_flag,
                "schedule_reference": debt.schedule_reference
            })),
        )
    }

    /// Extract Article 9 collateral items
    fn extract_article_9_items(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        article_9: &crate::models::collateral::Article9Collateral,
    ) -> Vec<CollateralItem> {
        let mut items = Vec::new();

        // Accounts
        if article_9.accounts.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "accounts",
                &article_9.accounts,
            ) {
                items.push(item);
            }
        }

        // Inventory
        if article_9.inventory.included {
            if let Some(item) = Self::extract_inventory_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                &article_9.inventory,
            ) {
                items.push(item);
            }
        }

        // Equipment
        if article_9.equipment.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "equipment",
                &article_9.equipment,
            ) {
                items.push(item);
            }
        }

        // Intellectual Property
        if article_9.intellectual_property.included {
            if let Some(item) = Self::extract_ip_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                &article_9.intellectual_property,
            ) {
                items.push(item);
            }
        }

        // Deposit Accounts
        if article_9.deposit_accounts.included {
            if let Some(item) = Self::extract_deposit_accounts_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                &article_9.deposit_accounts,
            ) {
                items.push(item);
            }
        }

        // Investment Property
        if article_9.investment_property.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "investment_property",
                &article_9.investment_property,
            ) {
                items.push(item);
            }
        }

        // General Intangibles
        if article_9.general_intangibles.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "general_intangibles",
                &article_9.general_intangibles,
            ) {
                items.push(item);
            }
        }

        // Chattel Paper
        if article_9.chattel_paper.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "chattel_paper",
                &article_9.chattel_paper,
            ) {
                items.push(item);
            }
        }

        // Documents
        if article_9.documents.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "documents",
                &article_9.documents,
            ) {
                items.push(item);
            }
        }

        // Goods
        if article_9.goods.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "goods",
                &article_9.goods,
            ) {
                items.push(item);
            }
        }

        // Instruments
        if article_9.instruments.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "instruments",
                &article_9.instruments,
            ) {
                items.push(item);
            }
        }

        // Books and Records
        if article_9.books_and_records.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "books_and_records",
                &article_9.books_and_records,
            ) {
                items.push(item);
            }
        }

        // Fixtures
        if article_9.fixtures.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "fixtures",
                &article_9.fixtures,
            ) {
                items.push(item);
            }
        }

        // Letter of Credit Rights
        if article_9.letter_of_credit_rights.included {
            if let Some(item) = Self::extract_article_9_category_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                "letter_of_credit_rights",
                &article_9.letter_of_credit_rights,
            ) {
                items.push(item);
            }
        }

        // Commercial Tort Claims
        if article_9.commercial_tort_claims.included {
            if let Some(item) = Self::extract_commercial_tort_claims_item(
                document_id,
                user_id,
                grantor_name,
                secured_party_name,
                &article_9.commercial_tort_claims,
            ) {
                items.push(item);
            }
        }

        items
    }

    /// Extract cash collateral item
    fn extract_cash_collateral_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        cash: &crate::models::collateral::CashCollateral,
    ) -> Option<CollateralItem> {
        let name = "Cash Collateral".to_string();

        let mut description_parts = vec!["Cash and cash equivalents".to_string()];

        if cash.cash_dominion_required {
            description_parts.push("Cash dominion required".to_string());
        }

        if cash.lockbox_required {
            description_parts.push("Lockbox required".to_string());
        }

        if let Some(min_amount) = cash.minimum_amount {
            description_parts.push(format!("Minimum amount: ${:.2}", min_amount));
        }

        let description = description_parts.join(" - ");

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "cash_collateral".to_string(),
                description,
            )
            .with_metadata(serde_json::json!({
                "cash_dominion_required": cash.cash_dominion_required,
                "lockbox_required": cash.lockbox_required,
                "minimum_amount": cash.minimum_amount
            })),
        )
    }

    /// Extract real property item
    fn extract_real_property_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        property: &crate::models::collateral::Property,
    ) -> Option<CollateralItem> {
        let address = property.address.as_deref().unwrap_or("");
        let property_type = property.property_type.as_deref().unwrap_or("real property");

        // Use address as name if available, otherwise generic name
        let name = if !address.is_empty() {
            format!("Real Property - {}", address)
        } else {
            "Real Property".to_string()
        };

        let mut description_parts = vec![property_type.to_string()];

        if !address.is_empty() {
            description_parts.push(format!("Located at: {}", address));
        }

        if property.mortgage_required {
            description_parts.push("Mortgage required".to_string());
        }

        let description = description_parts.join(" - ");

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "real_property".to_string(),
                description,
            )
            .with_address(address.to_string())
            .with_metadata(serde_json::json!({
                "property_type": property.property_type,
                "mortgage_required": property.mortgage_required
            })),
        )
    }

    /// Extract proceeds and products item
    fn extract_proceeds_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        proceeds: &crate::models::collateral::ProceedsAndProducts,
    ) -> Option<CollateralItem> {
        let name = "Proceeds and Products".to_string();
        let description = proceeds
            .description
            .clone()
            .unwrap_or_else(|| "All proceeds and products of pledged collateral".to_string());

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "proceeds_and_products".to_string(),
                description,
            )
            .with_metadata(serde_json::json!({
                "description": proceeds.description
            })),
        )
    }

    /// Extract generic Article 9 category item
    fn extract_article_9_category_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        category_type: &str,
        category: &crate::models::collateral::CollateralCategory,
    ) -> Option<CollateralItem> {
        let name = Self::format_category_name(category_type);
        let description = category
            .description
            .clone()
            .unwrap_or_else(|| format!("All {}", category_type.to_lowercase()));

        let metadata = serde_json::json!({
            "description": category.description,
            "eligibility_criteria": category.eligibility_criteria
        });

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                category_type.to_string(),
                description,
            )
            .with_metadata(metadata),
        )
    }

    /// Extract inventory item (special handling for locations/exclusions)
    fn extract_inventory_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        inventory: &crate::models::collateral::InventoryCollateral,
    ) -> Option<CollateralItem> {
        let name = "Inventory".to_string();
        let description = inventory
            .description
            .clone()
            .unwrap_or_else(|| "All inventory and stock".to_string());

        let metadata = serde_json::json!({
            "description": inventory.description,
            "eligibility_criteria": inventory.eligibility_criteria,
            "eligible_locations": inventory.eligible_locations,
            "excluded_inventory": inventory.excluded_inventory
        });

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "inventory".to_string(),
                description,
            )
            .with_metadata(metadata),
        )
    }

    /// Extract intellectual property item
    fn extract_ip_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        ip: &crate::models::collateral::IntellectualProperty,
    ) -> Option<CollateralItem> {
        let name = "Intellectual Property".to_string();
        let mut description_parts = Vec::new();

        if ip.patents.included {
            description_parts.push("Patents".to_string());
        }
        if ip.trademarks.included {
            description_parts.push("Trademarks".to_string());
        }
        if ip.copyrights.included {
            description_parts.push("Copyrights".to_string());
        }
        if ip.trade_secrets {
            description_parts.push("Trade Secrets".to_string());
        }

        let description = if description_parts.is_empty() {
            "All intellectual property".to_string()
        } else {
            format!(
                "Intellectual property including: {}",
                description_parts.join(", ")
            )
        };

        let metadata = serde_json::json!({
            "patents": {
                "included": ip.patents.included,
                "registration_required": ip.patents.registration_required,
                "specific_items": ip.patents.specific_items
            },
            "trademarks": {
                "included": ip.trademarks.included,
                "registration_required": ip.trademarks.registration_required,
                "specific_items": ip.trademarks.specific_items
            },
            "copyrights": {
                "included": ip.copyrights.included,
                "registration_required": ip.copyrights.registration_required
            },
            "trade_secrets": ip.trade_secrets,
            "excluded_ip": ip.excluded_ip
        });

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "intellectual_property".to_string(),
                description,
            )
            .with_metadata(metadata),
        )
    }

    /// Extract deposit accounts item
    fn extract_deposit_accounts_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        deposit_accounts: &crate::models::collateral::DepositAccounts,
    ) -> Option<CollateralItem> {
        let name = "Deposit Accounts".to_string();

        let mut description_parts = vec!["All deposit accounts".to_string()];

        if deposit_accounts.control_agreements_required {
            description_parts.push("Control agreements required".to_string());
        }

        if let Some(excluded_accounts) = &deposit_accounts.excluded_accounts {
            if !excluded_accounts.is_empty() {
                description_parts.push(format!("Excluding: {}", excluded_accounts.join(", ")));
            }
        }

        let description = description_parts.join(" - ");

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "deposit_accounts".to_string(),
                description,
            )
            .with_metadata(serde_json::json!({
                "control_agreements_required": deposit_accounts.control_agreements_required,
                "excluded_accounts": deposit_accounts.excluded_accounts
            })),
        )
    }

    /// Extract commercial tort claims item
    fn extract_commercial_tort_claims_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        tort_claims: &crate::models::collateral::CommercialTortClaims,
    ) -> Option<CollateralItem> {
        let name = "Commercial Tort Claims".to_string();

        let description = if let Some(specific_claims) = &tort_claims.specific_claims {
            if specific_claims.is_empty() {
                "All commercial tort claims".to_string()
            } else {
                format!(
                    "Commercial tort claims including: {}",
                    specific_claims.join(", ")
                )
            }
        } else {
            "All commercial tort claims".to_string()
        };

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "commercial_tort_claims".to_string(),
                description,
            )
            .with_metadata(serde_json::json!({
                "specific_claims": tort_claims.specific_claims
            })),
        )
    }

    /// Helper function to capitalize first letter
    fn capitalize_first(s: &str) -> String {
        let mut chars = s.chars();
        match chars.next() {
            None => String::new(),
            Some(first) => first.to_uppercase().chain(chars.as_str().chars()).collect(),
        }
    }

    /// Helper function to format instrument type for names
    fn format_instrument_type(instrument_type: &str) -> String {
        match instrument_type.to_lowercase().as_str() {
            "promissory note" => "Note".to_string(),
            "bond" => "Bond".to_string(),
            "debenture" => "Debenture".to_string(),
            _ => Self::capitalize_first(instrument_type),
        }
    }

    /// Helper function to format category names
    fn format_category_name(category_type: &str) -> String {
        match category_type {
            "accounts" => "Accounts Receivable".to_string(),
            "equipment" => "Equipment".to_string(),
            "inventory" => "Inventory".to_string(),
            "general_intangibles" => "General Intangibles".to_string(),
            "chattel_paper" => "Chattel Paper".to_string(),
            "documents" => "Documents".to_string(),
            "goods" => "Goods".to_string(),
            "instruments" => "Instruments".to_string(),
            "books_and_records" => "Books and Records".to_string(),
            "fixtures" => "Fixtures".to_string(),
            "investment_property" => "Investment Property".to_string(),
            "letter_of_credit_rights" => "Letter of Credit Rights".to_string(),
            _ => Self::capitalize_first(category_type),
        }
    }

    /// Extract excluded asset item
    fn extract_excluded_asset_item(
        document_id: &str,
        user_id: &str,
        grantor_name: &str,
        secured_party_name: &str,
        excluded_asset: &crate::models::collateral::ExcludedAsset,
    ) -> Option<CollateralItem> {
        let asset_type = excluded_asset
            .asset_type
            .as_deref()
            .unwrap_or("excluded asset");

        // Create name from asset type
        let name = format!("Excluded: {}", Self::capitalize_first(asset_type));

        // Build description from available fields
        let mut description_parts = Vec::new();

        description_parts.push(format!("{} (excluded from collateral)", asset_type));

        if let Some(exclusion_reason) = &excluded_asset.exclusion_reason {
            if !exclusion_reason.trim().is_empty() {
                description_parts.push(format!("Reason: {}", exclusion_reason));
            }
        }

        if let Some(description) = &excluded_asset.description {
            if !description.trim().is_empty() {
                description_parts.push(description.clone());
            }
        }

        let description = description_parts.join(" - ");

        Some(
            CollateralItem::new(
                document_id.to_string(),
                user_id.to_string(),
                grantor_name.to_string(),
                secured_party_name.to_string(),
                name,
                "excluded_asset".to_string(),
                description,
            )
            .with_metadata(serde_json::json!({
                "asset_type": excluded_asset.asset_type,
                "exclusion_reason": excluded_asset.exclusion_reason,
                "description": excluded_asset.description
            })),
        )
    }
}
