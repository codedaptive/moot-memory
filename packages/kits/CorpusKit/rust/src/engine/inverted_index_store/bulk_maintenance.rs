// bulk_maintenance.rs: `InvertedIndexStore` shard merge, `clear_all`, and the commit and document counts.

use std::collections::HashMap;
use std::sync::atomic::Ordering;

use persistence_kit::{IsolationLevel, StoragePredicate, StorageResult};

use super::InvertedIndexStore;

impl InvertedIndexStore {
    /// Transactions this store committed itself (see `durable_commits`).
    pub fn durable_commit_count(&self) -> u64 {
        self.durable_commits.load(Ordering::Relaxed)
    }

    // MARK: — Shard merge (bulk import)

    /// Merge a shard database's postings into the durable tables in ONE pass:
    /// the bulk-import seam. Parallel import workers each write their
    /// slice's postings into a private shard file (same iix_* schema, keyed
    /// with the estate configuration's key, the key `Storage::merge_shard`
    /// attaches it under; see `IngestPostingsShard`); the estate storage then
    /// attaches each shard and copies its rows with a single
    /// `INSERT OR REPLACE ... SELECT ... ORDER BY` per table, inside one
    /// transaction on the estate connection (`Storage::merge_shard`). SQLite
    /// performs the copy internally, and the ORDER BY walks the shard's
    /// primary-key b-tree so destination inserts arrive in key order (far
    /// fewer page writes and SQLCipher page-crypto ops than random-order
    /// per-row upserts). OR REPLACE keeps a queue-retry re-delivery
    /// idempotent (identical content gives identical postings).
    pub fn merge_shard(&self, shard_path: &str) -> StorageResult<()> {
        let copy_sql = [
            "INSERT OR REPLACE INTO iix_termfreqs (term, item_id, freq) \
             SELECT term, item_id, freq FROM shard.iix_termfreqs ORDER BY term, item_id"
                .to_string(),
            "INSERT OR REPLACE INTO iix_doclens (item_id, length) \
             SELECT item_id, length FROM shard.iix_doclens ORDER BY item_id"
                .to_string(),
        ];
        let merged = self.storage.merge_shard(shard_path, &copy_sql);
        self.invalidate();
        merged
    }

    /// Mark the built index stale after shard merges wrote the durable tables
    /// (`merge_shard`). The tables are the source of truth and the next query
    /// rebuilds from them; the worker-computed `items` are not copied into
    /// memory.
    pub fn fold_postings(&self, _items: &[(String, HashMap<String, usize>, usize)]) {
        self.invalidate();
    }

    /// Delete every persisted term frequency and document length, in one
    /// transaction, and drop the built index. The tables and their index
    /// remain. Used by `Corpus::destroy_recall_index`, the engine's teardown and the
    /// shared-content migration.
    pub fn clear_all(&self) -> StorageResult<()> {
        let outcome = self.storage.transaction(IsolationLevel::Serializable, &mut |txn| {
            let rows = txn.row_store();
            rows.delete("iix_termfreqs", &StoragePredicate::IsTrue)?;
            rows.delete("iix_doclens", &StoragePredicate::IsTrue)?;
            Ok(())
        });
        self.invalidate();
        outcome?;
        self.durable_commits.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Number of indexed documents, counted in the durable table; read errors are returned.
    pub fn document_count(&self) -> StorageResult<usize> {
        self.storage.row_store().count("iix_doclens", None)
    }
}
