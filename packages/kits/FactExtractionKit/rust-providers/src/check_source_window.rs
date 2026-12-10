use crate::arctic_selector::CandleArcticSelector;
use fact_extraction_kit::FactExtractionError;

impl CandleArcticSelector {
    /// Refuses `text` whose selector ids, `[CLS]` and `[SEP]` included, number
    /// more than 512, the one graph length the standalone selector runs.
    /// Swift's `RuntimeArcticFactSelector.find` refuses the same count with the
    /// same text.
    pub fn check_source_window(&self, text: &str) -> Result<(), FactExtractionError> {
        if self.input_ids(text).map_err(FactExtractionError::InferenceFailed)?.len() > 512 {
            return Err(FactExtractionError::InvalidRequest(
                "selector source exceeds 512 tokens".into(),
            ));
        }
        Ok(())
    }
}
