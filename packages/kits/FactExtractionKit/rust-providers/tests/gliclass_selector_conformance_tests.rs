//! Shared GLiClass runtime vectors, run by both ports (Swift:
//! `Tests/FactExtractionKitTests/GliclassSelectorConformanceTests.swift`):
//! prompt ids, windows, reserved markers, the finders' `<<` rewrite and
//! scoring. The runtime is exercised with a stub window scorer returning fixed
//! logits; no model loads. The finder package rules are in
//! `fact_finder_package_conformance.rs`.

use fact_extraction_kit_providers::gliclass_runtime::{
    classification_windows, label_window, load_prompt_tokenizer, prompt_ids, GliclassRuntimeBackend,
    ClassTokenPooling, GliclassRuntimeShape, GliclassWindow, GliclassWindowScorer, PromptTokens,
};
use fact_extraction_kit_providers::gliclass_member::rewrite_source;
use model_runtime_kit::{
    ClassificationRequest, ModelRuntimeBackend, RuntimeFailure, RuntimeLabel,
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc, Mutex, OnceLock},
};

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../Tests/Conformance")
}
fn vector(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(conformance().join(name)).unwrap()).unwrap()
}
fn tokenizer() -> tokenizers::Tokenizer {
    // Parse the shared vocabulary once; each backend keeps its own tokenizer
    // clone so the vector cases do not share mutable runtime state.
    static TOKENIZER: OnceLock<tokenizers::Tokenizer> = OnceLock::new();
    TOKENIZER.get_or_init(|| load_prompt_tokenizer(&conformance().join("gliclass_tokenizer_v1.json")).unwrap()).clone()
}
fn metaspace_tokenizer() -> tokenizers::Tokenizer {
    load_prompt_tokenizer(&conformance().join("gliclass_metaspace_tokenizer_v1.json")).unwrap()
}
fn strings(value: &Value) -> Vec<String> {
    serde_json::from_value(value.clone()).unwrap()
}
fn u32s(value: &Value) -> Vec<u32> {
    serde_json::from_value(value.clone()).unwrap()
}

/// Returns the next window's fixed logits and records every window it saw.
struct StubScorer {
    logits: Vec<Vec<f32>>,
    seen: Arc<Mutex<Vec<GliclassWindow>>>,
}
impl GliclassWindowScorer for StubScorer {
    fn logits(&mut self, window: &GliclassWindow, _: &AtomicBool) -> Result<Vec<f32>, RuntimeFailure> {
        let mut seen = self.seen.lock().unwrap();
        seen.push(window.clone());
        Ok(self.logits.get(seen.len() - 1).cloned().unwrap_or_else(|| vec![0.0; window.label_spans.len()]))
    }
}
fn backend(shape: GliclassRuntimeShape, logits: Vec<Vec<f32>>) -> (GliclassRuntimeBackend, Arc<Mutex<Vec<GliclassWindow>>>) {
    backend_over(tokenizer(), shape, logits)
}
fn backend_over(
    tokenizer: tokenizers::Tokenizer,
    shape: GliclassRuntimeShape,
    logits: Vec<Vec<f32>>,
) -> (GliclassRuntimeBackend, Arc<Mutex<Vec<GliclassWindow>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let scorer = StubScorer { logits, seen: seen.clone() };
    (GliclassRuntimeBackend::with_scorer(tokenizer, shape, false, Box::new(scorer)).unwrap(), seen)
}
fn request(labels: &[String], text: &str) -> ClassificationRequest {
    ClassificationRequest {
        request_id: uuid::Uuid::new_v4(),
        text: text.into(),
        labels: labels
            .iter()
            .enumerate()
            .map(|(i, text)| RuntimeLabel { id: format!("l{i}"), text: text.clone() })
            .collect(),
        multi_label: true,
        task_recipe: "test".into(),
        limit: labels.len().max(1),
        deadline_millis: i64::MAX,
    }
}

#[test]
fn invalid_gliclass_tokenizer_is_asset_mismatch() {
    let english = vector("gliclass_tokenizer_v1.json");
    let metaspace = vector("gliclass_metaspace_tokenizer_v1.json");
    let edited = |base: &Value, edit: &dyn Fn(&mut Value)| {
        let mut file = base.clone();
        edit(&mut file);
        file
    };
    let rows = [
        ("not a tokenizer", serde_json::json!({})),
        ("byte-level BPE under a Lowercase normalizer", edited(&english, &|file| file["normalizer"] = serde_json::json!({"type": "Lowercase"}))),
        ("Metaspace with prepend scheme first", edited(&metaspace, &|file| file["pre_tokenizer"]["prepend_scheme"] = "first".into())),
        ("no <<SEP>> added token", edited(&english, &|file| {
            file["added_tokens"].as_array_mut().unwrap().retain(|token| token["content"] != "<<SEP>>");
        })),
    ];
    let directory = tempfile::tempdir().unwrap();
    for (name, file) in rows {
        let path = directory.path().join("tokenizer.json");
        std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        assert_eq!(load_prompt_tokenizer(&path).unwrap_err(), RuntimeFailure::AssetMismatch, "{name}");
    }
}

#[test]
fn prompt_tokens_are_read_from_the_tokenizer() {
    let rows = [
        ("English", tokenizer(), PromptTokens { open: 50_281, close: 50_282, label: 50_368, separator: 50_369, pad: 50_283,
            open_token: "[CLS]".into(), close_token: "[SEP]".into() }),
        ("Metaspace", metaspace_tokenizer(), PromptTokens { open: 2, close: 1, label: 310, separator: 311, pad: 0,
            open_token: "<bos>".into(), close_token: "<eos>".into() }),
    ];
    for (name, tokenizer, expected) in rows {
        assert_eq!(PromptTokens::read(&tokenizer).unwrap(), expected, "{name}");
    }
}

#[test]
fn metaspace_prompt_ids_equal_the_hf_reference() {
    let v = vector("gliclass_metaspace_prompt_ids_v1.json");
    assert_eq!(v["tokenizer"], "gliclass_metaspace_tokenizer_v1.json");
    let tok = metaspace_tokenizer();
    let cases = v["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let (ids, _) = prompt_ids(&tok, &strings(&case["labels"]), case["text"].as_str().unwrap()).unwrap();
        assert_eq!(ids, u32s(&case["ids"]), "{}", case["name"]);
    }
}

#[test]
fn prompt_ids_equal_the_hf_reference() {
    let v = vector("gliclass_prompt_ids_v1.json");
    assert_eq!(v["tokenizer"], "gliclass_tokenizer_v1.json");
    let tok = tokenizer();
    let cases = v["cases"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let (ids, special) = prompt_ids(&tok, &strings(&case["labels"]), case["text"].as_str().unwrap()).unwrap();
        assert_eq!(ids, u32s(&case["ids"]), "{}", case["name"]);
        assert_eq!(special, u32s(&case["special_tokens_mask"]), "{}", case["name"]);
    }
}

#[test]
fn windows_match_the_shared_vector() {
    let v = vector("gliclass_prompt_ids_v1.json");
    let tokens = PromptTokens::read(&tokenizer()).unwrap();
    let cases: BTreeMap<String, &Value> =
        v["cases"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap().to_owned(), c)).collect();
    for w in v["windows"]["cases"].as_array().unwrap() {
        let case = cases[w["case"].as_str().unwrap()];
        let (ids, special) = (u32s(&case["ids"]), u32s(&case["special_tokens_mask"]));
        let limit = w["limit"].as_u64().unwrap() as usize;
        let result = classification_windows(&ids, &special, limit, tokens.separator);
        if let Some(error) = w["error"].as_str() {
            assert_eq!(error, "resourceDenied");
            assert_eq!(result.unwrap_err(), RuntimeFailure::ResourceDenied, "{}@{limit}", w["case"]);
            continue;
        }
        let windows = result.unwrap();
        let expected: Vec<Vec<u32>> = serde_json::from_value(w["windows"].clone()).unwrap();
        assert_eq!(windows, expected, "{}@{limit}", w["case"]);
        let spans: Vec<Vec<[usize; 2]>> = serde_json::from_value(w["label_spans"].clone()).unwrap();
        let label_count = case["labels"].as_array().unwrap().len();
        for (window, spans) in windows.into_iter().zip(spans) {
            let pooled = label_window(window, label_count, tokens.label, tokens.separator, false).unwrap();
            assert_eq!(pooled.label_spans.iter().map(|&(a, b)| [a, b]).collect::<Vec<_>>(), spans);
        }
    }
}

#[test]
fn runtime_refuses_the_members_reserved_markers() {
    let shape = GliclassRuntimeShape { label_capacity: 25, sequence_length: 1024, temperature: 1.0, class_token_pooling: ClassTokenPooling::Average };
    let four = ["<<LABEL>>", "<<SEP>>", "[CLS]", "[SEP]"];
    let rows = [
        ("English", tokenizer(), four.to_vec(), false),
        ("Metaspace", metaspace_tokenizer(), [four.as_slice(), &["<bos>", "<eos>"]].concat(), true),
    ];
    for (name, tokenizer, expected, refuses_bos) in rows {
        assert_eq!(PromptTokens::read(&tokenizer).unwrap().reserved_markers(), expected, "{name}");
        let (mut runtime, _) = backend_over(tokenizer, shape, vec![]);
        let result = runtime.classify(&request(&["person".to_string()], "a <bos> b"), &AtomicBool::new(false));
        assert_eq!(result.err() == Some(RuntimeFailure::ReservedMarker), refuses_bos, "{name}");
    }
    for case in vector("gliclass_selector_v1.json")["runtime_markers"]["cases"].as_array().unwrap() {
        let labels = strings(&case["labels"]);
        let (mut runtime, _) = backend(shape, vec![]);
        let result = runtime.classify(&request(&labels, case["text"].as_str().unwrap()), &AtomicBool::new(false));
        if case["reject"].as_bool().unwrap() {
            assert_eq!(result.unwrap_err(), RuntimeFailure::ReservedMarker, "{}", case["text"]);
        } else {
            assert_eq!(result.unwrap().scores.len(), labels.len(), "{}", case["text"]);
        }
    }
}

#[test]
fn finders_rewrite_double_angles_as_python_replace() {
    for case in vector("gliclass_selector_v1.json")["rewrite"]["cases"].as_array().unwrap() {
        assert_eq!(rewrite_source(case["input"].as_str().unwrap()), case["output"].as_str().unwrap(), "{:?}", case["input"]);
    }
}

#[test]
fn probability_is_sigmoid_of_max_window_logit_over_temperature() {
    let prompts = vector("gliclass_prompt_ids_v1.json");
    for s in vector("gliclass_selector_v1.json")["scoring"]["cases"].as_array().unwrap() {
        let case = prompts["cases"].as_array().unwrap().iter().find(|c| c["name"] == s["prompt_case"]).unwrap();
        let limit = s["limit"].as_u64().unwrap() as usize;
        let expected: Vec<Vec<u32>> = prompts["windows"]["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["case"] == s["prompt_case"] && w["limit"].as_u64() == Some(limit as u64))
            .map(|w| serde_json::from_value(w["windows"].clone()).unwrap())
            .unwrap_or_else(|| vec![u32s(&case["ids"])]);
        let logits: Vec<Vec<f32>> = serde_json::from_value(s["window_logits"].clone()).unwrap();
        let shape = GliclassRuntimeShape {
            label_capacity: s["label_capacity"].as_u64().unwrap() as usize,
            sequence_length: limit,
            temperature: s["temperature"].as_f64().unwrap(),
            class_token_pooling: ClassTokenPooling::Average,
        };
        let (mut runtime, seen) = backend(shape, logits.clone());
        let result = runtime
            .classify(&request(&strings(&case["labels"]), case["text"].as_str().unwrap()), &AtomicBool::new(false))
            .unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.iter().map(|w| w.ids.clone()).collect::<Vec<_>>(), expected, "{}", s["name"]);
        assert_eq!(seen.len(), logits.len(), "{}", s["name"]);
        let probabilities: Vec<f64> = serde_json::from_value(s["probabilities"].clone()).unwrap();
        assert_eq!(result.scores.len(), probabilities.len());
        for (score, p) in result.scores.iter().zip(probabilities) {
            assert!((score.value - p).abs() < 1e-12, "{} {}: {} != {p}", s["name"], score.label_id, score.value);
        }
    }
}

/// A request past the member's limits is refused before any window is scored:
/// more labels than its shape holds (26 on a 25-label shape) and text over
/// 131,072 bytes are `ResourceDenied`. Swift twin:
/// `GliclassSelectorConformanceTests.limits`.
#[test]
fn limits() {
    let shape = GliclassRuntimeShape { label_capacity: 25, sequence_length: 1024, temperature: 1.0, class_token_pooling: ClassTokenPooling::Average };
    let labels: Vec<String> = (0..26).map(|i| format!("label {i}")).collect();
    let rows: [(&str, Vec<String>, String); 2] = [
        ("26 labels on a 25-label shape", labels, "x".into()),
        ("text over 131,072 bytes", vec!["a".into()], "a".repeat(131_073)),
    ];
    for (name, labels, text) in rows {
        let (mut runtime, seen) = backend(shape, vec![]);
        assert_eq!(runtime.classify(&request(&labels, &text), &AtomicBool::new(false)).unwrap_err(),
            RuntimeFailure::ResourceDenied, "{name}");
        assert!(seen.lock().unwrap().is_empty(), "{name}: a window was scored");
    }
}
