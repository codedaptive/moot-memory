//! Shared graph-selection and padding cases. Swift: `graphSelectionAndPadding`.
use fact_extraction_kit_providers::arctic_selector::{graph_length, padded_inputs};
use serde::Deserialize;

#[derive(Deserialize)]
struct Vector { cases: Vec<Case> }
#[derive(Deserialize)]
struct Case {
    name: String,
    lengths: Vec<usize>,
    tokens: Vec<u32>,
    pad_token_id: u32,
    length: Option<usize>,
    ids: Option<Vec<u32>>,
    mask: Option<Vec<u32>>,
}

#[test]
fn graph_selection_and_padding() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../Tests/Conformance/arctic_member_sizes_v1.json");
    let vector: Vector = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(vector.cases.len(), 12);
    for case in vector.cases {
        assert_eq!(graph_length(case.tokens.len(), &case.lengths), case.length, "{}", case.name);
        if let Some(length) = case.length {
            let (ids, mask) = padded_inputs(&case.tokens, length, case.pad_token_id);
            assert_eq!(Some(ids), case.ids, "{} ids", case.name);
            assert_eq!(Some(mask), case.mask, "{} mask", case.name);
        }
    }
}
