use fact_extraction_kit::{FactExtractionError, FactJudgeCandidate};
use fact_extraction_kit_providers::cross_encoder_judge::{CrossEncoderJudge, CrossEncoderScorer, CrossEncoderTokenizer};
use fact_extraction_kit_providers::cross_encoder_judge_text::{split_sentences, CrossEncoderPromptFormat};
use fact_extraction_kit_providers::FactJudgePackage;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};

const DIGEST: &str = "c4236ef2b29fcc514254f2f9c27210b20ab6f59720475dd5e1b7cc84f5d9c4bf";

fn tokenizer_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("tokenizer.json"), serde_json::to_vec(&super::cross_encoder_judge_conformance::minimal_tokenizer()).unwrap()).unwrap();
    dir
}

fn tokenizer(dir: &tempfile::TempDir) -> CrossEncoderTokenizer {
    CrossEncoderTokenizer::load(&dir.path().join("tokenizer.json")).unwrap()
}

fn candidate() -> FactJudgeCandidate {
    FactJudgeCandidate { template: "a".into(), variant: None, fields: Default::default() }
}

fn manifest(architecture: &str, runtime: &str, format: &str) -> Value {
    json!({"schema_version": 2, "architecture": architecture, "runtime": runtime,
        "prompt_format": format, "template_sha256": DIGEST, "max_tokens": 512,
        "files": {"model":"model.onnx", "tokenizer":"tokenizer.json"}})
}

fn package(m: Value) -> tempfile::TempDir {
    let bytes = serde_json::to_vec(&super::cross_encoder_judge_conformance::minimal_tokenizer()).unwrap();
    super::fact_judge_package_rules::package(&[("model.onnx", b"not a model"), ("tokenizer.json", &bytes)], m)
}

fn refusal(m: Value, expected: &str) {
    let dir = package(m);
    match FactJudgePackage::load(dir.path(), DIGEST) {
        Err(FactExtractionError::InvalidRequest(reason)) => assert_eq!(reason, expected),
        Err(other) => panic!("unexpected error: {other:?}"),
        Ok(_) => panic!("package accepted instead of {expected}"),
    }
}

#[test]
fn rc_chunkmax_v2_splitter_worked_examples() {
    let v2 = CrossEncoderPromptFormat::ChunkmaxV2;
    assert_eq!(v2.id(), "cross-encoder-nli-chunkmax-v2");
    for (text, expected) in [
        ("四。終わり", vec!["四。", "終わり"]),
        ("甲。　乙", vec!["甲。", "乙"]),
        ("a。。b", vec!["a。", "。", "b"]),
        ("x．y", vec!["x．y"]),
        ("問？答！済；了", vec!["問？", "答！", "済；", "了"]),
        ("a.b", vec!["a.b"]),
    ] { assert_eq!(split_sentences(text, v2), expected, "{text:?}"); }
}

#[test]
fn rc_chunkmax_v1_keeps_cjk_unsplit() {
    let v1 = CrossEncoderPromptFormat::ChunkmaxV1;
    assert_eq!(v1.id(), "cross-encoder-nli-chunkmax-v1");
    assert_eq!(split_sentences("四。終わり", v1), ["四。終わり"]);
}

#[test]
fn rc_onnx_package_loads_without_loading_its_model() {
    let dir = package(manifest("cross-encoder-judge-v1", "onnx", "cross-encoder-nli-chunkmax-v2"));
    let loaded = FactJudgePackage::load(dir.path(), DIGEST).unwrap();
    assert_eq!(loaded.runtime.as_deref(), Some("onnx"));
    assert_eq!(loaded.prompt_format, "cross-encoder-nli-chunkmax-v2");
}

#[test]
fn rc_prompt_format_is_specific_to_architecture_and_runtime() {
    refusal(manifest("cross-encoder-judge-v1", "onnx", "cross-encoder-nli-chunkmax-v1"),
        "judge prompt_format is not the architecture's own");
}

#[test]
fn rc_wrong_runtime_is_refused_before_format() {
    const V2_REFUSAL: &str = "judge package is cross-encoder-judge-v2; this port does not run it (Swift on coreai only)";
    for (arch, runtime, expected) in [
        ("cross-encoder-judge-v1", "candle", "judge package is for the candle runtime; this port runs onnx"),
        ("cross-encoder-judge-v2", "candle", V2_REFUSAL),
        ("cross-encoder-judge-v1", "coreai", "judge package is for the coreai runtime; this port runs onnx"),
        ("cross-encoder-judge-v2", "coreai", V2_REFUSAL),
        ("cross-encoder-judge-v2", "onnx", V2_REFUSAL),
        ("bonsai-heads-v1", "onnx", "judge package is for the onnx runtime; this port runs candle"),
        ("bonsai-heads-v1", "coreai", "judge package is for the coreai runtime; this port runs candle"),
        ("bonsai-lora-v1", "onnx", "judge package is for the onnx runtime; this port runs candle"),
        ("bonsai-lora-v1", "coreai", "judge package is for the coreai runtime; this port runs candle"),
    ] { refusal(manifest(arch, runtime, "wrong-format"), expected); }
}

struct FakeScorer {
    values: Vec<f32>,
    calls: Mutex<Vec<(Vec<i64>, Vec<i64>)>>,
}
impl FakeScorer {
    fn new(values: Vec<f32>) -> Self { Self { values, calls: Mutex::new(Vec::new()) } }
}
impl CrossEncoderScorer for FakeScorer {
    fn p_true(&self, ids: &[i64], mask: &[i64]) -> Result<f32, FactExtractionError> {
        let mut calls = self.calls.lock().unwrap();
        calls.push((ids.to_vec(), mask.to_vec()));
        Ok(self.values[(calls.len() - 1).min(self.values.len() - 1)])
    }
}

#[test]
fn rc_padded_feeds_and_maximum_over_chunks() {
    let dir = tokenizer_dir();
    let scorer = Arc::new(FakeScorer::new(vec![0.2, 0.9, 0.4]));
    let judge = CrossEncoderJudge::new(tokenizer(&dir), scorer.clone(), 512);
    let text = "a. ".repeat(1000);
    assert!((judge.score(&candidate(), &text).unwrap() - 0.9).abs() < 0.000001);
    let calls = scorer.calls.lock().unwrap();
    assert!(calls.len() >= 2);
    for (ids, mask) in calls.iter() {
        assert_eq!(ids.len(), 512);
        assert_eq!(mask.len(), 512);
        let real = mask.iter().take_while(|&&n| n == 1).count();
        assert!(real > 3 && real < 512);
        assert!(mask[real..].iter().all(|&n| n == 0));
        assert!(ids[real..].iter().all(|&n| n == 0));
        assert_eq!(ids[0], 1);
        assert_eq!(ids[real - 1], 2);
    }
}

#[test]
fn rc_probability_boundaries_and_invalid_values() {
    let dir = tokenizer_dir();
    for value in [0.0, 1.0] {
        let scorer = Arc::new(FakeScorer::new(vec![value]));
        let judge = CrossEncoderJudge::new(tokenizer(&dir), scorer, 512);
        assert_eq!(judge.score(&candidate(), "a").unwrap(), f64::from(value));
    }
    for value in [-0.0001, 1.0001, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let scorer = Arc::new(FakeScorer::new(vec![value]));
        let judge = CrossEncoderJudge::new(tokenizer(&dir), scorer, 512);
        assert!(matches!(judge.score(&candidate(), "a"), Err(FactExtractionError::InferenceFailed(reason)) if reason == "cross-encoder judge: P(true) is not a probability"), "{value:?}");
    }
}

#[test]
fn rc_failed_load_is_cached() {
    let dir = tokenizer_dir();
    let loads = Arc::new(AtomicUsize::new(0));
    let counter = loads.clone();
    let judge = CrossEncoderJudge::lazy(tokenizer(&dir), move || -> Result<Arc<dyn CrossEncoderScorer>, FactExtractionError> {
        counter.fetch_add(1, Ordering::SeqCst);
        Err(FactExtractionError::InvalidRequest("model load failed".into()))
    }, 512);
    for _ in 0..2 {
        assert!(matches!(judge.score(&candidate(), "a"), Err(FactExtractionError::InvalidRequest(reason)) if reason == "model load failed"));
        assert_eq!(loads.load(Ordering::SeqCst), 1);
    }
}

#[test]
fn rc_over_limit_claim_does_not_load_or_score() {
    let dir = tokenizer_dir();
    let loads = Arc::new(AtomicUsize::new(0));
    let scorer = Arc::new(FakeScorer::new(vec![0.5]));
    let counter = loads.clone();
    let fake = scorer.clone();
    let judge = CrossEncoderJudge::lazy(tokenizer(&dir), move || -> Result<Arc<dyn CrossEncoderScorer>, FactExtractionError> {
        counter.fetch_add(1, Ordering::SeqCst);
        Ok(fake.clone())
    }, 8);
    let claim = FactJudgeCandidate { template: "a ".repeat(100), variant: None, fields: Default::default() };
    assert!(matches!(judge.score(&claim, "a"), Err(FactExtractionError::InferenceFailed(reason)) if reason.starts_with("cross-encoder judge: claim is ") && reason.ends_with("leaving no premise token in the package's max_tokens 8")));
    assert_eq!(loads.load(Ordering::SeqCst), 0);
    assert!(scorer.calls.lock().unwrap().is_empty());
}
