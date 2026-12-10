use super::*;
use candle_core::Device;
use model_runtime_kit::{ModelComputeUnit, ModelPlacements};
use ModelComputeUnit::*;

fn is_cpu(device: &Device) -> bool { matches!(device, Device::Cpu) }

#[test]
fn a_gpu_failure_loads_on_the_cpu() {
    let record = ModelPlacements::default();
    let mut asked = Vec::new();
    let (value, placement) = load_recording("bonsai heads", Gpu, &record, |reason| reason, |device| {
        asked.push(is_cpu(device));
        if is_cpu(device) { Ok("cpu") } else { Err("gpu load failed".to_string()) }
    }).unwrap();
    assert_eq!(value, "cpu");
    assert_eq!(placement.unit, Cpu);
    assert_eq!(placement.requested_unit, Gpu);
    assert_eq!(asked.last(), Some(&true));
    // On macOS the GPU rung ran and failed; elsewhere it has no backend. Either way it is the reason.
    let reason = placement.fallback_reason.clone().unwrap();
    assert!(reason == "gpu: gpu load failed" || reason.starts_with("gpu: no Metal device") || reason == "gpu: no gpu backend in this port",
        "{reason}");
    assert_eq!(record.all(), [placement]);
}

#[test]
fn every_unit_failing_errors_with_the_last_error_and_records_nothing() {
    let record = ModelPlacements::default();
    let error = load_recording("tiny", NeuralEngine, &record, |reason| reason, |device| -> Result<(), String> {
        Err(if is_cpu(device) { "cpu load failed".into() } else { "gpu load failed".into() })
    }).unwrap_err();
    assert_eq!(error, "cpu load failed");
    assert!(record.all().is_empty());
}

#[test]
fn a_gpu_preferred_model_never_asks_the_engine() {
    // Nothing in this port can ask the engine; the ladder from the GPU has no engine rung at all.
    assert_eq!(Gpu.fallback_order(), [Gpu, Cpu]);
    let record = ModelPlacements::default();
    let (_, placement) = load_recording("bonsai base", Gpu, &record, |reason| reason, |_| Ok::<_, String>(())).unwrap();
    assert!(!placement.fallback_reason.clone().unwrap_or_default().contains("neural-engine"));
}

#[test]
fn an_engine_preference_starts_at_the_first_available_unit_and_says_so() {
    let record = ModelPlacements::default();
    let (_, placement) = load_recording("tiny", NeuralEngine, &record, |reason| reason, |_| Ok::<_, String>(())).unwrap();
    assert_eq!(placement.requested_unit, NeuralEngine);
    assert_eq!(placement.unit, available_units()[0]);
    assert!(placement.fallback_reason.clone().unwrap().starts_with("neural-engine: no neural-engine backend in this port"));
}
