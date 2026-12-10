//! Which inference runtime the Rust factories build the encoders on
//! (RUST_ONNX_ENCODER_SPEC Part 3).
//!
//! ONNX Runtime is the Rust build's runtime on every platform. On Apple
//! hardware its Core ML provider runs the graphs on the Neural Engine. candle is an explicit setting for
//! tests and for the decoders. There is no fallback between them: a runtime
//! that cannot load reports `ModelUnavailable` with the reason, and the lane
//! is off.
//!
//! The setting is read the way `configured_encode_threads` reads its own:
//! one environment variable, `MOOTX01_ENCODER_RUNTIME`, with `onnx` the
//! default and `candle` the only other value. An unknown value is the
//! default, so a typo never silently picks the test runtime.

mod configured_encoder_runtime;
mod encoder_runtime_default;
mod encoder_runtime_display;
mod encoder_runtime_environment_key;
mod encoder_runtime_impl;

pub use configured_encoder_runtime::configured_encoder_runtime;
pub use encoder_runtime_environment_key::ENCODER_RUNTIME_ENVIRONMENT_KEY;

/// An inference runtime a factory can build on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EncoderRuntime {
    /// ONNX Runtime over the fixed-shape fp16 export (the default).
    Onnx,
    /// candle over the Hugging Face safetensors triple (tests, decoders).
    Candle,
}

#[cfg(test)]
mod tests;
