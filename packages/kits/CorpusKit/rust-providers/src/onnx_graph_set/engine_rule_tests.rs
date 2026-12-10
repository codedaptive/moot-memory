use corpus_kit::encoder::EncoderError;

use super::*;
use super::engine_rule::gpu_list_barred;
use super::providers_for::providers_for;
use crate::engine_refusal::with_log_reader;

/// The bar and the note (no assets needed): only a GPU list under Wait after
/// a refusal is barred; a refusal under Wait is noted process-wide, and
/// under FallBack nothing is noted and the walk goes on.
#[test]
fn the_wait_rule_notes_a_refusal_and_bars_gpu_lists_after_one() {
    use PlacementUnit::{Cpu, Gpu, NeuralEngine};
    assert!(gpu_list_barred(Gpu, EngineRefusalRule::Wait, true));
    assert!(!gpu_list_barred(Gpu, EngineRefusalRule::Wait, false));
    assert!(!gpu_list_barred(Gpu, EngineRefusalRule::FallBack, true));
    assert!(!gpu_list_barred(NeuralEngine, EngineRefusalRule::Wait, true) && !gpu_list_barred(Cpu, EngineRefusalRule::Wait, true));
    assert!(!noted_if_waiting(EngineRefusalRule::FallBack));
    assert!(noted_if_waiting(EngineRefusalRule::Wait));
    assert!(model_runtime_kit::process_policy::engine_refused_in_process());
}

/// The Arctic graphs, when `MOOT_ONNX_ENCODER_ASSETS` and `ORT_DYLIB_PATH` name them (as
/// `onnx_encoder_tests` reads them); none otherwise, and the test says it did not run.
fn arctic() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var("MOOT_ONNX_ENCODER_ASSETS").ok()?).join("arctic-embed-s-w60/ArcticEmbedS");
    (std::env::var("ORT_DYLIB_PATH").is_ok() && dir.is_dir()).then_some(dir)
}

/// The compute ladder (every model has a GPU fallback): on
/// macOS an engine request registers Core ML with the engine, then Core ML
/// with the GPU, and `choose_providers` ends at the CPU provider alone; a
/// GPU request starts at the GPU list; a CPU request registers no list.
#[cfg(target_os = "macos")]
#[test]
fn an_engine_request_walks_the_engine_then_the_gpu_then_the_cpu() {
    let units = |unit| providers_for(unit, &std::env::temp_dir()).into_iter()
        .map(|(_, placement)| placement.unit).collect::<Vec<_>>();
    assert_eq!(units(PlacementUnit::NeuralEngine), [PlacementUnit::NeuralEngine, PlacementUnit::Gpu]);
    assert_eq!(units(PlacementUnit::Gpu), [PlacementUnit::Gpu]);
    assert!(units(PlacementUnit::Cpu).is_empty());
}

/// Under the `Wait` rule a refused engine plan ends the open with that
/// refusal, and no session is made on the GPU (the set is never built).
#[cfg(target_os = "macos")]
#[test]
fn under_the_wait_rule_a_refused_engine_plan_fails_the_open() {
    let Some(dir) = arctic() else {
        eprintln!("engine_rule_tests: MOOT_ONNX_ENCODER_ASSETS or ORT_DYLIB_PATH unset; the wait-rule test did not run");
        return;
    };
    let cache = crate::test_scratch::ScratchDir::new("engine-wait-cache");
    let refused: Box<crate::engine_refusal::LogReader> =
        Box::new(|_| Ok(vec!["Hardware fall back after plan build failure.".into()]));
    let opened = with_log_reader(refused, || OnnxGraphSet::open_with(&dir, "ArcticEmbedS", "arctic-embed-s-w60", &cache,
        PlacementUnit::NeuralEngine, EngineRefusalRule::Wait, 2, OnnxCallBounds::live()));
    assert!(matches!(opened, Err(EncoderError::EngineRefused(ref reason)) if reason.contains("Neural Engine refused")));
}
