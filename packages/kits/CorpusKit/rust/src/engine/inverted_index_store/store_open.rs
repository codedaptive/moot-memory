// store_open.rs: `InvertedIndexStore` construction (`new`, `open_for_storage`, `open_readonly_for_storage`) and `invalidate`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use persistence_kit::{BackendConfiguration, Storage, StorageResult};

use super::InvertedIndexStore;
use crate::schema_profile::inverted_index_declaration;

impl InvertedIndexStore {
    /// A store over the estate storage, whose schema already includes the
    /// `iix_*` tables (the engine's operating profile declares them).
    pub fn new(storage: Arc<dyn Storage>) -> Self {
        InvertedIndexStore {
            storage,
            cached: Mutex::new(None),
            generation: AtomicU64::new(0),
            durable_commits: AtomicU64::new(0),
        }
    }

    /// Migrate the `iix_*` tables onto the estate storage, then open a store
    /// over it. For a caller whose own schema does not declare the tables
    /// (the 1.0 `Corpus`, the shared-content migration).
    pub fn open_for_storage(storage: &Arc<dyn Storage>) -> StorageResult<Self> {
        storage.migrate(&inverted_index_declaration())?;
        Ok(Self::new(Arc::clone(storage)))
    }

    /// Open a store over existing `iix_*` tables without DDL, for the
    /// read-only engine. On a SQLite estate the tables must already exist:
    /// the columns query hydration reads are validated without reading the
    /// index. Other backends hold whatever the storage holds.
    pub fn open_readonly_for_storage(storage: &Arc<dyn Storage>) -> StorageResult<Self> {
        if matches!(storage.configuration().backend, BackendConfiguration::Sqlite { .. }) {
            let rows = storage.row_store();
            rows.query_projected("iix_termfreqs", &["term", "item_id", "freq"], None, &[], Some(1), None)?;
            rows.query_projected("iix_doclens", &["item_id", "length"], None, &[], Some(1), None)?;
        }
        Ok(Self::new(Arc::clone(storage)))
    }

    /// Mark the built index stale. Every mutation of this store calls it, and
    /// a caller whose own transaction ran `index_into` calls it again once that
    /// transaction has ended, committed or rolled back: a query that loaded
    /// while the transaction was open read the tables mid-transaction (rows a
    /// rollback discards on the one SQLite connection; the pre-commit tables
    /// on a pooled backend) and must not keep serving what it read.
    pub fn invalidate(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
        *self.cached.lock().expect("mutex poisoned") = None;
    }
}
