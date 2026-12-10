// document_writes.rs: `InvertedIndexStore` document writes: `index`, `index_into`, `index_batch` and `remove`.

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::Ordering;

use persistence_kit::{Column, IsolationLevel, RowStore, StoragePredicate, StorageResult, TypedValue};

use super::InvertedIndexStore;

/// The most documents `index_batch` sets aside in one batch before it treats
/// the failures as the storage's rather than the documents' and returns the
/// error. Each set-aside costs one more pass over the batch, so this bounds a
/// batch at `MAX_SET_ASIDE + 1` passes.
const MAX_SET_ASIDE: usize = 8;

impl InvertedIndexStore {
    // MARK: — Document indexing

    /// Index a document's tokenized terms in a transaction of its own.
    ///
    /// Re-indexing an existing item replaces all its term frequencies
    /// atomically. No column of these tables holds a time, so it takes no
    /// instant.
    pub fn index(&self, item_id: &str, tokens: &[String]) -> StorageResult<()> {
        let outcome = self.storage.transaction(IsolationLevel::Serializable, &mut |txn| {
            self.index_into(item_id, tokens, txn.row_store().as_ref())
        });
        self.invalidate();
        outcome?;
        self.durable_commits.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Index a document's tokenized terms through `rows`, the caller's open
    /// transaction (`txn.row_store()`). The postings commit or roll back with
    /// that transaction, so a batch of documents costs one commit.
    ///
    /// Re-indexing replaces the item's postings: its old rows are deleted,
    /// then one row per distinct term and its length row are inserted. The
    /// delete leaves no row under the item, so plain inserts cannot collide,
    /// and they skip the conflict pre-read an upsert makes per row.
    pub fn index_into(&self, item_id: &str, tokens: &[String], rows: &dyn RowStore) -> StorageResult<()> {
        Self::delete_rows(rows, item_id)?;
        if !tokens.is_empty() {
            let mut tf: HashMap<&str, i64> = HashMap::new();
            for token in tokens {
                *tf.entry(token.as_str()).or_insert(0) += 1;
            }
            for (term, freq) in tf {
                let mut values = BTreeMap::new();
                values.insert("term".to_string(), TypedValue::Text(term.to_string()));
                values.insert("item_id".to_string(), TypedValue::Text(item_id.to_string()));
                values.insert("freq".to_string(), TypedValue::Int(freq));
                rows.insert("iix_termfreqs", values)?;
            }
            let mut values = BTreeMap::new();
            values.insert("item_id".to_string(), TypedValue::Text(item_id.to_string()));
            values.insert("length".to_string(), TypedValue::Int(tokens.len() as i64));
            rows.insert("iix_doclens", values)?;
        }
        self.invalidate();
        Ok(())
    }

    /// Index a batch of documents in ONE transaction of this store's own and
    /// return the item IDs whose postings could not be written.
    ///
    /// A document whose write fails rolls the transaction back; it is set
    /// aside and the transaction is run again without it, so the failed
    /// documents are left unindexed and every other document commits
    /// together. A batch with no failing document costs one commit.
    ///
    /// The storage reports a document's own fault (a constraint) and a fault
    /// of the storage (a full disk, a missing table) alike, so the failures are
    /// told apart by where they land. A storage fault fails the first write of
    /// every pass: two passes in a row failing on their first document, or more
    /// than `MAX_SET_ASIDE` documents set aside, return the error instead of
    /// blaming documents, as does a failure of the transaction itself (begin
    /// or commit). The caller's batch is then retried whole.
    pub fn index_batch(&self, items: &[(&str, &[String])]) -> StorageResult<Vec<String>> {
        let mut failed: Vec<String> = Vec::new();
        let mut previous_failed_first = false;
        loop {
            // (item id, whether it was the pass's first write) of a document
            // whose write failed in this pass.
            let mut newly_failed: Option<(String, bool)> = None;
            let outcome = self.storage.transaction(IsolationLevel::Serializable, &mut |txn| {
                let rows = txn.row_store();
                let mut first = true;
                for (item_id, tokens) in items {
                    if failed.iter().any(|f| f == item_id) {
                        continue;
                    }
                    if let Err(error) = self.index_into(item_id, tokens, rows.as_ref()) {
                        newly_failed = Some((item_id.to_string(), first));
                        return Err(error);
                    }
                    first = false;
                }
                Ok(())
            });
            self.invalidate();
            match (outcome, newly_failed) {
                (Ok(()), _) => {
                    self.durable_commits.fetch_add(1, Ordering::Relaxed);
                    return Ok(failed);
                }
                (Err(error), Some((item_id, failed_first))) => {
                    if (failed_first && previous_failed_first) || failed.len() >= MAX_SET_ASIDE {
                        return Err(error);
                    }
                    previous_failed_first = failed_first;
                    failed.push(item_id);
                }
                (Err(error), None) => return Err(error),
            }
        }
    }

    /// Remove a document from the index, in a transaction of its own.
    pub fn remove(&self, item_id: &str) -> StorageResult<()> {
        let outcome = self.storage.transaction(IsolationLevel::Serializable, &mut |txn| {
            Self::delete_rows(txn.row_store().as_ref(), item_id)
        });
        self.invalidate();
        outcome?;
        self.durable_commits.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn delete_rows(rows: &dyn RowStore, item_id: &str) -> StorageResult<()> {
        for table in ["iix_termfreqs", "iix_doclens"] {
            rows.delete(
                table,
                &StoragePredicate::Eq(
                    Column::new(table, "item_id"),
                    TypedValue::Text(item_id.to_string()),
                ),
            )?;
        }
        Ok(())
    }
}
