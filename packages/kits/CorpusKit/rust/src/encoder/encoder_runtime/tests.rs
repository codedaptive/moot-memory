// tests.rs: unit tests of the runtime setting.

use super::*;

#[test]
fn onnx_is_the_default_and_candle_is_explicit() {
    assert_eq!(EncoderRuntime::default(), EncoderRuntime::Onnx);
    assert_eq!(EncoderRuntime::parse("candle"), Some(EncoderRuntime::Candle));
    assert_eq!(EncoderRuntime::parse(" onnx "), Some(EncoderRuntime::Onnx));
    assert_eq!(EncoderRuntime::parse("coreml"), None);
    assert_eq!(EncoderRuntime::Candle.to_string(), "candle");
}
