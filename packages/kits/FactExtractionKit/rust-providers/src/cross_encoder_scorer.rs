//! The cross-encoder judge's model seam (`cross_encoder_judge::CrossEncoderJudge`).
use fact_extraction_kit::FactExtractionError;

/// One padded pair's P(true), as the model emits it: `input_ids` and
/// `attention_mask` are both `max_tokens` long
/// (`cross_encoder_judge_text::padded_feed`). The judge, not the scorer,
/// refuses a value that is not a probability. The product's scorer is
/// `onnx_cross_encoder::OnnxCrossEncoder`.
pub trait CrossEncoderScorer: Send + Sync {
    fn p_true(&self, input_ids: &[i64], attention_mask: &[i64]) -> Result<f32, FactExtractionError>;
}
