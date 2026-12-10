use super::available_units;
use candle_core::Device;
use model_runtime_kit::{load_on_ladder, ModelComputeUnit, ModelPlacement, ModelPlacements};
use std::fmt::Display;

/// The candle device of an available `unit`, or why it cannot be made.
fn device(unit: ModelComputeUnit) -> Result<Device, String> {
    match unit {
        #[cfg(target_os = "macos")]
        ModelComputeUnit::Gpu => Device::new_metal(0).map_err(|error| format!("no Metal device: {error}")),
        ModelComputeUnit::Cpu => Ok(Device::Cpu),
        other => Err(format!("no {} backend in this port", other.as_str())),
    }
}

/// `load` on the device of each rung from `preferred` down, recorded in
/// `placements` and logged once. `failure` turns a device that cannot be made
/// into the caller's error.
///
/// Errors with the last rung's error when every unit fails.
pub fn load_recording<T, E: Display>(
    model: &str,
    preferred: ModelComputeUnit,
    placements: &ModelPlacements,
    failure: impl Fn(String) -> E,
    mut load: impl FnMut(&Device) -> Result<T, E>,
) -> Result<(T, ModelPlacement), E> {
    let loaded = load_on_ladder(model, preferred, available_units(), placements,
        || failure(format!("no unit from {} has a backend in this port", preferred.as_str())),
        |unit| load(&device(unit).map_err(&failure)?));
    match &loaded {
        Ok((_, placement)) => eprintln!("mootx01: fact model {placement}"),
        Err(error) => eprintln!("mootx01: fact model {model}: every unit from {} failed: {error}", preferred.as_str()),
    }
    loaded
}
