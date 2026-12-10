//! `CandleNLProvider`'s `SpanInference` impl.

use super::CandleNLProvider;

/// Span-encoder seam: ONE batched forward over the non-empty texts;
/// empty texts map to `vec![]` (the encoder turns those into the zero
/// vector). Same partition-and-merge as `embed_batch`, minus the SimHash.
impl corpus_kit::encoder::SpanInference for CandleNLProvider {
    fn pooled_batch(
        &self,
        texts: &[&str],
    ) -> Result<Vec<Vec<f32>>, corpus_kit::encoder::EncoderError> {
        let mut positions: Vec<usize> = Vec::new();
        let mut nonempty: Vec<&str> = Vec::new();
        for (i, &t) in texts.iter().enumerate() {
            if !t.is_empty() {
                positions.push(i);
                nonempty.push(t);
            }
        }
        let mut out = vec![Vec::new(); texts.len()];
        if nonempty.is_empty() {
            return Ok(out);
        }
        let pooled = self.forward_batch(&nonempty).map_err(|e| {
            corpus_kit::encoder::EncoderError::InferenceFailed(format!("{e:?}"))
        })?;
        for (pos, v) in positions.into_iter().zip(pooled) {
            out[pos] = v;
        }
        Ok(out)
    }
}
