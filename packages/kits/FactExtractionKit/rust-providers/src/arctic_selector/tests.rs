use super::*;
use super::arctic_placement_request::arctic_placement_request;
use super::candle_arctic_selector_scoring::probabilities;
use super::manifest::Manifest;
use super::selector_tokenizer::selector_tokenizer;
use super::validate_policy::validate_policy;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tokenizers::Tokenizer;

/// The Arctic placement records Swift's preferred unit and, loaded on the
/// CPU, the port's gap below it (no model needed). Swift twin: `units()`.
#[test]
fn the_arctic_placement_records_swifts_preferred_unit_and_the_gap() {
    use model_runtime_kit::{load_on_ladder, ModelComputeUnit, ModelPlacements};
    assert_eq!(arctic_placement_request(ARCTIC_MEMBER_ARCHITECTURE), ("finder member", ModelComputeUnit::NeuralEngine));
    assert_eq!(arctic_placement_request("arctic-cls-multihead-v1"), ("selector", ModelComputeUnit::Gpu));
    let record = ModelPlacements::default();
    let (_, placement) = load_on_ladder("arctic finder member m", ModelComputeUnit::NeuralEngine, &[ModelComputeUnit::Cpu],
        &record, || String::new(), |_| Ok::<_, String>(())).unwrap();
    assert_eq!(placement.unit, ModelComputeUnit::Cpu);
    assert_eq!(placement.fallback_reason.as_deref(),
        Some("neural-engine: no neural-engine backend in this port; gpu: no gpu backend in this port"));
}
#[test]
#[ignore = "requires an independently exported selector contract fixture"]
fn exported_selector_forward_parity() {
    let directory = PathBuf::from(
        std::env::var("MOOT_SELECTOR_CONTRACT_FIXTURE").expect("fixture directory"),
    );
    let manifest: Manifest = serde_json::from_slice(
        &std::fs::read(directory.join("selector_manifest.json")).unwrap(),
    )
    .unwrap();
    let reference: serde_json::Value =
        serde_json::from_slice(&std::fs::read(directory.join("reference.json")).unwrap())
            .unwrap();
    let selector = CandleArcticSelector::load(&directory, &manifest.template_sha256).unwrap();
    let observed = selector
        .score_heads(reference["text"].as_str().unwrap())
        .unwrap();
    for (name, spec) in &manifest.heads {
        let logits: Vec<f32> = reference["logits"][name]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let expected = probabilities(&logits, &spec.kind, 1.0).unwrap();
        for (label, expected) in spec.labels.iter().zip(expected) {
            assert!(
                (observed[name][label] - expected).abs() < 1e-5,
                "{name}/{label}: {} != {expected}",
                observed[name][label]
            );
        }
    }
    selector.unload().unwrap();
    assert!(selector.loaded.lock().unwrap().is_none());
    assert_eq!(
        selector
            .score_heads(reference["text"].as_str().unwrap())
            .unwrap(),
        observed
    );
    assert!(CandleArcticSelector::load(&directory, &"0".repeat(64)).is_err());
}
#[test]
fn manifest_policy_is_optional_and_range_checked() {
    let base = r#"{"schema_version":1,"architecture":"arctic-cls-multihead-v1","template_sha256":"x","head_hidden_size":8,"heads":{"categories":{"labels":["age"],"kind":"multilabel"}}"#;
    let plain: Manifest = serde_json::from_str(&(base.to_owned() + "}")).unwrap();
    assert_eq!((plain.threshold, plain.top_k), (None, None));
    let policy: Manifest = serde_json::from_str(&(base.to_owned() + r#","threshold":0.4,"top_k":2}"#)).unwrap();
    assert_eq!((policy.threshold, policy.top_k), (Some(0.4), Some(2)));
    assert!(validate_policy(None, None).is_ok());
    assert!(validate_policy(Some(0.4), Some(2)).is_ok());
    for (threshold, top_k) in [(Some(0.0), None), (Some(1.0), None), (Some(f64::NAN), None), (None, Some(0))] {
        assert!(validate_policy(threshold, top_k).is_err(), "{threshold:?} {top_k:?}");
    }
}
#[test]
fn load_refuses_an_out_of_range_policy_before_reading_weights() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("templates")).unwrap();
    std::fs::write(
        dir.path().join("templates/age.json"),
        r#"{"schema_version":2,"template":"age","parent":"Demographics","shape":"factoid","bit":0,"fields":["subject","value","qualifier"],"field_types":{"subject":"string","value":"string","qualifier":"string"},"required_fields":["subject","value"],"variants":{},"slot_map":{"subject":["subject"],"value":["age"]},"fixed":{},"extras":[],"projection":{"subject":["subject"],"predicates":[{"predicate":"other_fact","object":"value"}]}}"#,
    )
    .unwrap();
    let digest = template_directory_digest(&dir.path().join("templates")).unwrap();
    let load = |policy: &str| {
        std::fs::write(
            dir.path().join("selector_manifest.json"),
            format!(r#"{{"schema_version":1,"architecture":"arctic-cls-multihead-v1","template_sha256":"{digest}","head_hidden_size":8,"heads":{{"categories":{{"labels":["age"],"kind":"multilabel"}}}}{policy}}}"#),
        )
        .unwrap();
        CandleArcticSelector::load(dir.path(), &digest).err().unwrap()
    };
    assert_eq!(load(r#","threshold":1.5"#), "selector threshold or top_k out of range");
    assert_eq!(load(r#","top_k":0"#), "selector threshold or top_k out of range");
    // A valid policy passes on to the next check: the weights are absent here.
    assert_eq!(load(r#","threshold":0.4,"top_k":2"#), "selector package weights absent");
    assert_eq!(load(""), "selector package weights absent");
}
/// The standalone manifest's integers are integer literals, as Swift's
/// `ArcticSelectorManifest` reads them: a float `schema_version` or `top_k`,
/// a negative or an over-range value does not parse.
#[test]
fn the_standalone_manifests_integers_are_integer_literals() {
    let base = r#"{"architecture":"arctic-cls-multihead-v1","template_sha256":"x","head_hidden_size":8,"heads":{"categories":{"labels":["age"],"kind":"multilabel"}}"#;
    assert!(serde_json::from_str::<Manifest>(&(base.to_owned() + r#","schema_version":1,"top_k":2}"#)).is_ok());
    for extra in [r#","schema_version":1.0}"#, r#","schema_version":1e0}"#, r#","schema_version":-1}"#, r#","schema_version":4294967297}"#,
                  r#","schema_version":1,"top_k":2.0}"#] {
        assert!(serde_json::from_str::<Manifest>(&(base.to_owned() + extra)).is_err(), "{extra}");
    }
}
#[test]
fn probabilities_stable_and_independent() {
    assert_eq!(
        probabilities(&[0., 0.], "multilabel", 1.0).unwrap(),
        vec![0.5, 0.5]
    );
    let p = probabilities(&[1000., 1000.], "categorical", 1.0).unwrap();
    assert_eq!(p, vec![0.5, 0.5]);
    assert!(probabilities(&[f32::NAN], "multilabel", 1.0).is_err());
    // A finder member's temperature divides the logit before the sigmoid.
    assert_eq!(
        probabilities(&[2.0], "multilabel", 2.0).unwrap(),
        vec![1.0 / (1.0 + (-1.0f64).exp())]
    );
}
/// The Arctic selector's split tokenizer over the vector's vocab: the
/// vocab written as a vocab.txt (id = line index, the form Swift reads),
/// the BERT pipeline, and the five BERT special tokens declared as special
/// added tokens as the shipped `tokenizer.json` declares them, passed
/// through the production `selector_tokenizer`. The vector's literal
/// special-token cases therefore prove that the production configuration
/// reads `[SEP]` and its siblings in user text as Swift does.
fn vector_tokenizer(vocab: &[String]) -> Tokenizer {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), vocab.join("\n") + "\n").unwrap();
    file_tokenizer(file.path())
}
fn file_tokenizer(vocab: &Path) -> Tokenizer {
    let mut tokenizer = wordpiece_split_tokenizer(vocab).unwrap();
    let specials: Vec<tokenizers::AddedToken> = ["[PAD]", "[UNK]", "[CLS]", "[SEP]", "[MASK]"]
        .into_iter()
        .map(|token| tokenizers::AddedToken::from(token, true))
        .collect();
    tokenizer.add_special_tokens(&specials);
    selector_tokenizer(tokenizer).unwrap()
}
#[test]
fn source_split_matches_shared_swift_vector() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = manifest.join("../Tests/Conformance/arctic_span_split_v2.json");
    let vector: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(vector["rule"], SPAN_RULE_VERSION);
    let vocab: Vec<String> = serde_json::from_value(vector["vocab"].clone()).unwrap();
    let tok = vector_tokenizer(&vocab);
    // The real-vocab cases read the Arctic vocab.txt at its repo path, checked first.
    let arctic_path = manifest
        .join("../../../..")
        .join(vector["arctic_vocab"]["path"].as_str().unwrap());
    assert_eq!(
        format!("{:x}", Sha256::digest(std::fs::read(&arctic_path).unwrap())),
        vector["arctic_vocab"]["sha256"].as_str().unwrap()
    );
    let arctic = file_tokenizer(&arctic_path);
    let cases = vector["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let limit = case["limit"].as_u64().unwrap() as usize;
        let tok = if case["vocab"] == "arctic" { &arctic } else { &tok };
        let result = split_source(tok, text, limit);
        if case["error"].as_bool() == Some(true) {
            assert!(result.is_err(), "{name}: expected an error");
            continue;
        }
        let spans = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        let expected: Vec<[usize; 2]> =
            serde_json::from_value(case["spans"].clone()).unwrap();
        let observed: Vec<[usize; 2]> = spans
            .iter()
            .map(|s| [s.start_scalar, s.end_scalar])
            .collect();
        assert_eq!(observed, expected, "{name}");
        assert_eq!(
            spans.iter().map(|s| s.text.as_str()).collect::<String>(),
            text,
            "{name}: spans do not rebuild the source"
        );
        for span in &spans {
            assert_eq!(
                text.chars()
                    .skip(span.start_scalar)
                    .take(span.end_scalar - span.start_scalar)
                    .collect::<String>(),
                span.text,
                "{name}: span text differs from its scalar range"
            );
        }
    }
}
