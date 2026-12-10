use super::load_recording;
use candle_core::Device;
use model_runtime_kit::{ModelComputeUnit, ModelPlacements};
use std::fmt::Display;

/// `load_recording` into the process's record (`ModelPlacements::shared()`),
/// returning the loaded value.
pub fn load<T, E: Display>(
    model: &str,
    preferred: ModelComputeUnit,
    failure: impl Fn(String) -> E,
    load: impl FnMut(&Device) -> Result<T, E>,
) -> Result<T, E> {
    load_recording(model, preferred, ModelPlacements::shared(), failure, load).map(|(value, _)| value)
}
