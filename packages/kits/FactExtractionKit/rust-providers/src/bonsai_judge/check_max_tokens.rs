use super::errors::invalid;
use crate::bonsai_judge_text::BONSAI_TEXT_TOKEN_CAP;
use fact_extraction_kit::FactExtractionError;

/// A judge's `max_tokens` is in 1..=2,047, as the package rule requires; the
/// judges check it before reading any file, as Swift's inits do, so both ports
/// report this refusal first.
pub(super) fn check_max_tokens(max_tokens: usize) -> Result<(), FactExtractionError> {
    if max_tokens == 0 || max_tokens > BONSAI_TEXT_TOKEN_CAP {
        return Err(invalid(format!("max_tokens {max_tokens} is outside 1..={BONSAI_TEXT_TOKEN_CAP}")));
    }
    Ok(())
}
