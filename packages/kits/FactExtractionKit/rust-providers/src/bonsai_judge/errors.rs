use fact_extraction_kit::FactExtractionError;

pub(super) fn failed(reason: impl std::fmt::Display) -> FactExtractionError {
    FactExtractionError::InferenceFailed(format!("bonsai judge: {reason}"))
}
pub(super) fn invalid(reason: impl std::fmt::Display) -> FactExtractionError {
    FactExtractionError::InvalidRequest(format!("bonsai judge: {reason}"))
}
/// A compute-ladder rung whose device cannot be made (`candle_ladder`).
pub(super) fn unavailable_device(reason: String) -> FactExtractionError {
    FactExtractionError::Unavailable(format!("bonsai judge: {reason}"))
}
