//! Unit tests for `check_judge_runtime` (Rust's refusal texts).
use super::check_judge_runtime;
use fact_extraction_kit::FactExtractionError;

fn reason(architecture: &str, runtime: Option<&str>) -> Option<String> {
    match check_judge_runtime(architecture, runtime) {
        Ok(()) => None,
        Err(FactExtractionError::InvalidRequest(reason)) => Some(reason),
        Err(other) => panic!("{architecture} {runtime:?}: {other:?}"),
    }
}

#[test]
fn each_judge_runs_on_its_own_runtime_here() {
    for (architecture, runtime) in [
        ("cross-encoder-judge-v1", "onnx"),
        ("cross-encoder-judge-v2", "onnx"),
        ("bonsai-heads-v1", "candle"),
        ("bonsai-lora-v1", "candle"),
    ] {
        assert_eq!(reason(architecture, Some(runtime)), None, "{architecture} {runtime}");
    }
}

#[test]
fn another_known_runtime_is_refused_by_name() {
    for (architecture, runtime, expected) in [
        ("cross-encoder-judge-v1", "coreai", "judge package is for the coreai runtime; this port runs onnx"),
        ("cross-encoder-judge-v1", "candle", "judge package is for the candle runtime; this port runs onnx"),
        ("cross-encoder-judge-v2", "coreai", "judge package is for the coreai runtime; this port runs onnx"),
        ("bonsai-heads-v1", "coreai", "judge package is for the coreai runtime; this port runs candle"),
        ("bonsai-lora-v1", "onnx", "judge package is for the onnx runtime; this port runs candle"),
    ] {
        assert_eq!(reason(architecture, Some(runtime)).as_deref(), Some(expected), "{architecture} {runtime}");
    }
}

#[test]
fn an_unknown_or_missing_runtime_is_refused() {
    assert_eq!(reason("cross-encoder-judge-v1", Some("mlx")).as_deref(), Some("unsupported judge runtime"));
    assert_eq!(reason("bonsai-heads-v1", Some("ONNX")).as_deref(), Some("unsupported judge runtime"));
    assert_eq!(reason("cross-encoder-judge-v1", None).as_deref(), Some("judge package names no runtime"));
}
