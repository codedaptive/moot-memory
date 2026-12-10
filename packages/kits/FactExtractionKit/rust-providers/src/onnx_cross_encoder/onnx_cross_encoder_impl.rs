//! `OnnxCrossEncoder::load`: builds the judge's ONNX session and checks its signature.
//!
//! No unit test: loading needs ONNX Runtime and a real `model.onnx`. It is
//! exercised by `tests/integration/cross_encoder_judge_rc.rs`
//! (`rc_v23_onnx_package_scores_twice_and_records_cpu` and
//! `rc_v30_onnx_package_scores_twice_and_records_cpu`, integration group),
//! which return early, covering nothing, unless `MOOT_CROSS_ENCODER_JUDGE_V23_ONNX`
//! or `MOOT_CROSS_ENCODER_JUDGE_V30_ONNX` names a package, and need
//! `ORT_DYLIB_PATH`. Its signature check is unit-tested in
//! `cross_encoder_session_signature/check_session_signature_tests.rs`.
use super::OnnxCrossEncoder;
use crate::cross_encoder_session_signature::check_session_signature;
use fact_extraction_kit::FactExtractionError;
use model_runtime_kit::{load_on_ladder, ModelComputeUnit, ModelPlacements};
use ort::session::Session;
use ort::value::ValueType;
use std::path::Path;
use std::sync::Mutex;

fn invalid(reason: impl std::fmt::Display) -> FactExtractionError {
    FactExtractionError::InvalidRequest(format!("cross-encoder judge: {reason}"))
}

impl OnnxCrossEncoder {
    /// Initializes ONNX Runtime (`onnx_runtime_lib::initialize(None)`: the
    /// library already loaded, else the configured path, else
    /// `ORT_DYLIB_PATH`), builds the session over `model` and checks its
    /// signature (`check_session_signature`), recording the placement
    /// `cross-encoder judge` at the CPU. Every failure is `InvalidRequest`, so
    /// the judge keeps it as it is (`CrossEncoderJudge`): a runtime that does
    /// not load or a session that does not build is `cross-encoder judge:
    /// <reason>`; another signature is its own refusal, and records no placement.
    pub fn load(model: &Path) -> Result<Self, FactExtractionError> {
        let cpu = ModelComputeUnit::Cpu;
        let (session, _) = load_on_ladder("cross-encoder judge", cpu, &[cpu], ModelPlacements::shared(),
            || invalid("no CPU backend"), |_| Self::session(model))?;
        Ok(Self { session: Mutex::new(session) })
    }

    fn session(model: &Path) -> Result<Session, FactExtractionError> {
        onnx_runtime_lib::initialize(None).map_err(invalid)?;
        let session = Session::builder().and_then(|builder| builder.commit_from_file(model)).map_err(invalid)?;
        let element = |value: &ValueType| match value {
            ValueType::Tensor { ty, .. } => Some(*ty),
            _ => None,
        };
        let inputs: Vec<_> = session.inputs.iter().map(|i| (i.name.as_str(), element(&i.input_type))).collect();
        let outputs: Vec<_> = session.outputs.iter().map(|o| (o.name.as_str(), element(&o.output_type))).collect();
        check_session_signature(&inputs, &outputs)?;
        Ok(session)
    }
}
