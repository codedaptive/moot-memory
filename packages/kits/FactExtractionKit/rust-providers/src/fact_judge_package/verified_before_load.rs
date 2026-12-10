use super::support::invalid;
use fact_extraction_kit::FactExtractionError;

/// `verify` again, then `load`: the model reads the files long after the
/// package hashed them, so a second hash just before every read keeps a file
/// changed in between from ever being loaded. A difference is `InvalidRequest`
/// ("judge package files changed before the model loaded") and `load` never
/// runs: the reason Swift's `VerifiedFactJudge` gives before its compile.
pub(super) fn verified_before_load<T>(
    verify: impl FnOnce() -> Result<(), FactExtractionError>,
    load: impl FnOnce() -> Result<T, FactExtractionError>,
) -> Result<T, FactExtractionError> {
    verify().map_err(|_| invalid("judge package files changed before the model loaded"))?;
    load()
}
