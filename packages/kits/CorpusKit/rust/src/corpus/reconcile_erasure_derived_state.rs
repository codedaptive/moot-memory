// reconcile_erasure_derived_state.rs: `Corpus::reconcile_erasure_derived_state`, reconciles derived state with recorded erasures.

use super::*;

impl Corpus {
    /// Remove derived state for exactly the chunks covered by held erasure frontiers.
    /// Deletes BM25, the live reverse map and every held model's vector rows. It is
    /// idempotent and runs at open and after composition pull; no source-wide removal,
    /// timestamp write or clock allocation occurs here. Readers independently gate coverage.
    pub fn reconcile_erasure_derived_state(&self) -> CorpusKitResult<()> {
        let covered = self.bundle_store.covered_chunk_ids()?;
        for id in &covered {
            // Both ports' canonical UUID spellings can occur in derived string keys.
            for spelling in [id.to_string(), id.to_string().to_uppercase()] {
                self.inverted_index.remove(&spelling).map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
                for slot in &self.slots {
                    self.vector_store.delete_all_vectors(&spelling, &slot.model_id)
                        .map_err(|e| CorpusKitError::StoreUnavailable(format!("{e:?}")))?;
                }
            }
        }
        let mut csm = self.chunk_source_map.lock()
            .map_err(|_| CorpusKitError::StoreUnavailable("chunk-source map lock poisoned".into()))?;
        for id in covered { csm.remove(&id); }
        Ok(())
    }
}
