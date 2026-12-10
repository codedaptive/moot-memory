//! `providers_for`: the platform's provider lists for a requested unit, and
//! the per-platform lists it filters.

use std::path::Path;

use corpus_kit::encoder::{ComputePlacement, PlacementUnit};
use ort::execution_providers::ExecutionProviderDispatch;

/// The order of the compute units: a request for one tries it and every
/// later unit (neural-engine, gpu, cpu), never an earlier one.
fn unit_rank(unit: PlacementUnit) -> u8 {
    match unit {
        PlacementUnit::NeuralEngine => 0,
        PlacementUnit::Gpu => 1,
        PlacementUnit::Cpu => 2,
    }
}

/// The platform's provider lists for a request of `unit`: every list of
/// `preferred_providers` whose unit is `unit` or later, in the platform's
/// order. A CPU request gets none, so only the CPU provider is registered.
pub(super) fn providers_for(unit: PlacementUnit, cache_dir: &Path) -> Vec<(Vec<ExecutionProviderDispatch>, ComputePlacement)> {
    preferred_providers(cache_dir)
        .into_iter()
        .filter(|(_, placement)| unit_rank(placement.unit) >= unit_rank(unit))
        .collect()
}

/// The provider lists to try, most preferred first, each with the placement
/// it reports when accepted.
#[cfg(target_os = "macos")]
fn preferred_providers(cache_dir: &Path) -> Vec<(Vec<ExecutionProviderDispatch>, ComputePlacement)> {
    use ort::execution_providers::coreml::{CoreMLComputeUnits, CoreMLExecutionProvider, CoreMLModelFormat};
    let _ = std::fs::create_dir_all(cache_dir);
    let coreml = |units: CoreMLComputeUnits| {
        CoreMLExecutionProvider::default()
            .with_model_format(CoreMLModelFormat::MLProgram)
            .with_compute_units(units)
            .with_static_input_shapes(true)
            .with_model_cache_dir(cache_dir.to_string_lossy())
            .build()
            .error_on_failure()
    };
    vec![
        (vec![coreml(CoreMLComputeUnits::CPUAndNeuralEngine)], ComputePlacement::on(PlacementUnit::NeuralEngine, "coreml")),
        (vec![coreml(CoreMLComputeUnits::CPUAndGPU)], ComputePlacement::on(PlacementUnit::Gpu, "coreml")),
    ]
}

#[cfg(target_os = "windows")]
fn preferred_providers(_cache_dir: &Path) -> Vec<(Vec<ExecutionProviderDispatch>, ComputePlacement)> {
    use ort::execution_providers::{DirectMLExecutionProvider, OpenVINOExecutionProvider, QNNExecutionProvider};
    vec![
        (vec![QNNExecutionProvider::default().build().error_on_failure()], ComputePlacement::on(PlacementUnit::NeuralEngine, "qnn")),
        (vec![OpenVINOExecutionProvider::default().build().error_on_failure()], ComputePlacement::on(PlacementUnit::NeuralEngine, "openvino")),
        (vec![DirectMLExecutionProvider::default().build().error_on_failure()], ComputePlacement::on(PlacementUnit::Gpu, "directml")),
    ]
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn preferred_providers(_cache_dir: &Path) -> Vec<(Vec<ExecutionProviderDispatch>, ComputePlacement)> {
    use ort::execution_providers::{CUDAExecutionProvider, MIGraphXExecutionProvider, OpenVINOExecutionProvider};
    vec![
        (vec![CUDAExecutionProvider::default().build().error_on_failure()], ComputePlacement::on(PlacementUnit::Gpu, "cuda")),
        (vec![OpenVINOExecutionProvider::default().build().error_on_failure()], ComputePlacement::on(PlacementUnit::NeuralEngine, "openvino")),
        (vec![MIGraphXExecutionProvider::default().build().error_on_failure()], ComputePlacement::on(PlacementUnit::Gpu, "migraphx")),
    ]
}
