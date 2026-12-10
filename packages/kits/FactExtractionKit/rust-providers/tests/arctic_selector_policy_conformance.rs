//! The standalone Arctic selector package's routing rule (`arctic_findings`):
//! the shared `Tests/Conformance/arctic_selector_policy_v1.json` vector, run by
//! both ports (Swift: `ArcticSelectorPolicyConformanceTests`).
//! Also pins the 512-id refusal of standalone `find` (Swift: `ArcticSelectorFindTests`);
//! `check_source_window`'s refusal is in `tests/integration/arctic_selector_window_integration.rs`.

use crate::standalone_selector::standalone_selector;
use fact_extraction_kit::{FactExtractionError, FactSpanListSelector, FactTemplateFinding};
use fact_extraction_kit_providers::arctic_selector::arctic_findings;
use serde_json::Value;
use std::collections::BTreeMap;

#[test]
fn the_standalone_arctic_list_follows_the_shared_vector() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Tests/Conformance/arctic_selector_policy_v1.json");
    let vector: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = vector["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let categories: BTreeMap<String, f64> = serde_json::from_value(case["categories"].clone()).unwrap();
        let variants: BTreeMap<String, BTreeMap<String, f64>> = serde_json::from_value(case["variants"].clone()).unwrap();
        let top_k = case["top_k"].as_u64().map(|k| k as usize);
        let result = arctic_findings(&categories, &variants, case["threshold"].as_f64().unwrap(), top_k);
        if case["error"] == Value::Bool(true) {
            assert!(matches!(result, Err(FactExtractionError::InvalidRequest(_))), "{name}");
            continue;
        }
        let expected: Vec<FactTemplateFinding> = case["expected"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| FactTemplateFinding {
                template: e["template"].as_str().unwrap().into(),
                variant: e["variant"].as_str().map(Into::into),
                confidence: e["confidence"].as_f64().unwrap(),
            })
            .collect();
        assert_eq!(result.unwrap(), expected, "{name}");
    }
}

#[test]
fn standalone_selector_find_refuses_over_512_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let selector = standalone_selector(&dir);
    let mut failures = Vec::new();
    for (name, word, count, suffix, ids, refused) in [
        ("hello at limit", "hello", 510, "", 512, false),
        ("hello over limit", "hello", 511, "", 513, true),
        ("literal SEP at limit", "[SEP]", 170, "", 512, false),
        ("literal SEP over limit", "[SEP]", 170, " hello", 513, true),
    ] {
        let text = vec![word; count].join(" ") + suffix;
        let row = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_eq!(selector.input_ids(&text).unwrap().len(), ids, "{name}: input ids");
            let result = selector.find(&text);
            if refused {
                assert!(matches!(&result, Err(FactExtractionError::InvalidRequest(message)) if message == "selector source exceeds 512 tokens"), "{name}: {result:?}");
            } else {
                assert!(matches!(&result, Err(FactExtractionError::InferenceFailed(_))), "{name}: {result:?}");
            }
        }));
        if row.is_err() { failures.push(name); }
    }
    assert!(failures.is_empty(), "failed rows: {failures:?}");
}
