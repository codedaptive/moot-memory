// delete_all.rs: `BasisStore::delete_all` and `delete_all_into`.

use super::BasisStore;
use crate::error::CorpusKitResult;
use crate::store_unavailable::store_unavailable;
use persistence_kit::{RowStore, StoragePredicate};
use std::sync::Arc;

impl BasisStore {
    /// Delete every basis row. Used by `Corpus::destroy_recall_index` so a
    /// destroyed corpus leaves no orphaned trained basis behind. `IsTrue` is
    /// the always-match predicate (delete requires a predicate).
    pub fn delete_all(&self) -> CorpusKitResult<()> {
        self.delete_all_into(&self.storage.row_store())
    }

    /// Clear all basis parts through the caller's row handle; ownership is the caller's precondition.
    pub(crate) fn delete_all_into(&self, row_store: &Arc<dyn RowStore>) -> CorpusKitResult<()> {
        row_store
            .delete("corpus_provider_basis", &StoragePredicate::IsTrue)
            .map_err(|e| store_unavailable("basis delete", e))?;
        Ok(())
    }
}
