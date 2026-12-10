// configured_encoder_runtime.rs: `configured_encoder_runtime`, the runtime the environment names.

use super::{EncoderRuntime, ENCODER_RUNTIME_ENVIRONMENT_KEY};

/// The runtime `MOOTX01_ENCODER_RUNTIME` names, `onnx` when unset or not a
/// known value.
pub fn configured_encoder_runtime() -> EncoderRuntime {
    std::env::var(ENCODER_RUNTIME_ENVIRONMENT_KEY)
        .ok()
        .and_then(|value| EncoderRuntime::parse(&value))
        .unwrap_or_default()
}
