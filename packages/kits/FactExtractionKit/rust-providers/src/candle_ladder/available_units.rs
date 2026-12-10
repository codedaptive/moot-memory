use model_runtime_kit::ModelComputeUnit;

/// The units this build has a candle backend for, in ladder order.
pub fn available_units() -> &'static [ModelComputeUnit] {
    #[cfg(target_os = "macos")]
    { &[ModelComputeUnit::Gpu, ModelComputeUnit::Cpu] }
    #[cfg(not(target_os = "macos"))]
    { &[ModelComputeUnit::Cpu] }
}
