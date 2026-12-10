// delete_all.rs: the delete of every counts layout.

use super::CorpusProviderCountsStore;
use crate::error::{CorpusKitError, CorpusKitResult};
use persistence_kit::StoragePredicate;
use std::sync::Arc;

impl CorpusProviderCountsStore {
    /// Delete every counts row. Used by `Corpus::destroy_recall_index` so a
    /// destroyed corpus leaves no orphaned counts behind.
    pub fn delete_all(&self) -> CorpusKitResult<()> {
        self.delete_all_into(&self.storage.row_store())
    }

    /// Clear every counts layout in dependency order through the caller's row handle.
    /// This does not open a transaction or establish ownership of a shared provider slot.
    pub(crate) fn delete_all_into(
        &self,
        row_store: &Arc<dyn persistence_kit::RowStore>,
    ) -> CorpusKitResult<()> {
        // All restore layers must be cleared: surviving v4 rows would shadow a new blob.
        for table in [
            "corpus_provider_count_references",
            "corpus_provider_counts",
            "corpus_provider_vocab",
            "corpus_provider_term_dictionary",
            "corpus_provider_term_payload",
        ] {
            row_store
                .delete(table, &StoragePredicate::IsTrue)
                .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        }
        Ok(())
    }
}
