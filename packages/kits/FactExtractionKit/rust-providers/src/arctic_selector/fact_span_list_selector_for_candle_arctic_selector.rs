//! `CandleArcticSelector` as a `FactSpanListSelector`: the span split and the span's list.
use super::{split_source, CandleArcticSelector};
use fact_extraction_kit::{FactExtractionError, FactSpanListSelector, FactTemplateFinding, FactTemplateSourceSpan};

impl FactSpanListSelector for CandleArcticSelector {
    fn split(
        &self,
        text: &str,
        maximum_content_tokens: usize,
    ) -> Result<Vec<FactTemplateSourceSpan>, FactExtractionError> {
        split_source(&self.tokenizer, text, maximum_content_tokens)
            .map_err(FactExtractionError::InvalidRequest)
    }
    /// The span's list under the manifest policy (`findings`). Text over 512
    /// ids is refused first, by `check_source_window`.
    fn find(&self, text: &str) -> Result<Vec<FactTemplateFinding>, FactExtractionError> {
        self.check_source_window(text)?;
        let mut heads = self
            .score_heads(text)
            .map_err(FactExtractionError::InferenceFailed)?;
        let categories = heads
            .remove("categories")
            .ok_or_else(|| FactExtractionError::InferenceFailed("missing categories".into()))?;
        let variants = heads
            .into_iter()
            .filter_map(|(name, scores)| {
                name.strip_prefix("variant__")
                    .map(|template| (template.to_string(), scores))
            })
            .collect();
        self.findings(&categories, &variants)
    }
}
