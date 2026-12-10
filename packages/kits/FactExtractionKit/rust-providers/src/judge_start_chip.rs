//! The optional `start_chip` of a model judge manifest, checked after its
//! roles and before its files are hashed (`fact_judge_package`). Swift twin:
//! `FactJudgeStartChip.preferredUnit` in
//! `Sources/FactExtractionKitProviders/FactJudgeStartChip.swift`, whose Core AI
//! cross-encoder loads prefer that unit. This port's runtimes (candle, ONNX
//! Runtime) pick no unit from it, so it only refuses the values Swift refuses,
//! at the same point, so a bad `start_chip` is refused alike in both ports.
use fact_extraction_kit::FactExtractionError;

/// `Ok` when `manifest` is a JSON object whose `start_chip` is absent or
/// exactly `gpu`, `neural_engine` or `cpu`. Else `InvalidRequest`: "judge
/// manifest is invalid" for bytes that are not a JSON object, and "judge
/// manifest start_chip must be gpu, neural_engine or cpu" for any other value.
pub(crate) fn check_judge_start_chip(manifest: &[u8]) -> Result<(), FactExtractionError> {
    let Ok(serde_json::Value::Object(fields)) = serde_json::from_slice(manifest) else {
        return Err(FactExtractionError::InvalidRequest("judge manifest is invalid".to_owned()));
    };
    match fields.get("start_chip").map(serde_json::Value::as_str) {
        None | Some(Some("gpu" | "neural_engine" | "cpu")) => Ok(()),
        Some(_) => Err(FactExtractionError::InvalidRequest(
            "judge manifest start_chip must be gpu, neural_engine or cpu".to_owned(),
        )),
    }
}

#[cfg(test)]
#[path = "judge_start_chip_tests.rs"]
mod tests;
