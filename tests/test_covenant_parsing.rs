use arda_ingest::models::covenant::{Covenant, CovenantType};
use serde_json::{json, Value};

// Test parsing covenant with requirements
fn test_covenant_with_requirements() {
    let covenant_json = json!({
        "covenant_type": "Financial",
        "subtype": "Leverage Ratio",
        "definition": "Test definition",
        "test_frequency": "Quarterly",
        "requirements": {"max_leverage": 4.0},
        "actions_on_breach": ["Notify Lender"],
        "section_reference": null
    });

    let covenant: Covenant = serde_json::from_value(covenant_json).unwrap();
    println!(
        "✅ Covenant with requirements parsed successfully: {:?}",
        covenant.requirements
    );
}

// Test parsing covenant without requirements
fn test_covenant_without_requirements() {
    let covenant_json = json!({
        "covenant_type": "Financial",
        "subtype": "Leverage Ratio",
        "definition": "Test definition",
        "test_frequency": "Quarterly",
        "actions_on_breach": ["Notify Lender"],
        "section_reference": null
    });

    let covenant: Covenant = serde_json::from_value(covenant_json).unwrap();
    println!(
        "✅ Covenant without requirements parsed successfully: {:?}",
        covenant.requirements
    );
}

fn main() {
    println!("Testing covenant parsing with optional requirements...");
    test_covenant_with_requirements();
    test_covenant_without_requirements();
    println!("All tests passed!");
}
