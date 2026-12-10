// encoder_runtime_impl.rs: `impl EncoderRuntime`, the setting's spelling and its parse.

use super::EncoderRuntime;

impl EncoderRuntime {
    /// The setting's spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Onnx => "onnx",
            Self::Candle => "candle",
        }
    }

    /// The runtime a setting names, or `None` for anything else.
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "onnx" => Some(Self::Onnx),
            "candle" => Some(Self::Candle),
            _ => None,
        }
    }
}
