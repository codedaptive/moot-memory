//! Pins the 512-id refusal of the standalone Arctic selector's
//! `check_source_window`, over the standalone selector fixture, which loads a
//! real tokenizer from a temporary directory. Swift has no separate window
//! check: its counterpart, `ArcticSelectorFindTests`, pins the same refusal
//! through standalone `find`.

use crate::standalone_selector::standalone_selector;
use fact_extraction_kit::FactExtractionError;

#[test]
fn selector_source_window_refuses_over_512_ids() {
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
            let result = selector.check_source_window(&text);
            if refused {
                assert!(matches!(&result, Err(FactExtractionError::InvalidRequest(message)) if message == "selector source exceeds 512 tokens"), "{name}: {result:?}");
            } else {
                assert!(matches!(&result, Ok(())), "{name}: {result:?}");
            }
        }));
        if row.is_err() { failures.push(name); }
    }
    assert!(failures.is_empty(), "failed rows: {failures:?}");
}
