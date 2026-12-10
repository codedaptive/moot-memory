//! `CrossEncoderScorer` for `OnnxCrossEncoder`: one ONNX run per padded pair.
//!
//! No unit test: scoring needs ONNX Runtime and a real `model.onnx`. It is
//! exercised by `tests/integration/cross_encoder_judge_rc.rs`
//! (`rc_v23_onnx_package_scores_twice_and_records_cpu` and
//! `rc_v30_onnx_package_scores_twice_and_records_cpu`, integration group),
//! which return early, covering nothing, unless `MOOT_CROSS_ENCODER_JUDGE_V23_ONNX`
//! or `MOOT_CROSS_ENCODER_JUDGE_V30_ONNX` names a package, and need
//! `ORT_DYLIB_PATH`.
use super::OnnxCrossEncoder;
use crate::cross_encoder_scorer::CrossEncoderScorer;
use fact_extraction_kit::FactExtractionError;
use ort::value::Tensor;

fn failed(reason: impl std::fmt::Display) -> FactExtractionError {
    FactExtractionError::InferenceFailed(format!("cross-encoder judge: {reason}"))
}

impl CrossEncoderScorer for OnnxCrossEncoder {
    /// The pair's `p_true`: the output's one value. A run that fails, or an
    /// output that is not one float32, is `InferenceFailed`.
    fn p_true(&self, input_ids: &[i64], attention_mask: &[i64]) -> Result<f32, FactExtractionError> {
        let tensor = |values: &[i64]| Tensor::from_array(([1usize, values.len()], values.to_vec())).map_err(failed);
        let inputs = vec![("input_ids", tensor(input_ids)?), ("attention_mask", tensor(attention_mask)?)];
        let mut session = self.session.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let outputs = session.run(inputs).map_err(failed)?;
        let output = outputs.get("p_true").ok_or_else(|| failed("the run has no p_true"))?;
        let (_, values) = output.try_extract_tensor::<f32>().map_err(failed)?;
        match values {
            [p] => Ok(*p),
            _ => Err(failed("p_true is not one value")),
        }
    }
}
