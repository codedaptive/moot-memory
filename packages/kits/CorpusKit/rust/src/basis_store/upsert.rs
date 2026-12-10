// upsert.rs: `BasisStore::upsert` and `upsert_into`, and the part writer they share.

use super::{BasisStore, PersistedBasis};
use crate::error::CorpusKitResult;
use crate::store_unavailable::store_unavailable;
use persistence_kit::{Column, IsolationLevel, RowStore, StorageError, StoragePredicate, TypedValue};
use std::collections::BTreeMap;
use std::sync::Arc;

impl BasisStore {
    /// Insert or replace the basis for a provider key.
    ///
    /// The blob is split into chunks of at most `chunk_byte_limit` bytes. All
    /// existing parts for (model_id, model_version) are deleted, then fresh
    /// parts are inserted — within a single serializable transaction so the
    /// basis becomes visible atomically.
    pub fn upsert(&self, row: &PersistedBasis) -> CorpusKitResult<()> {
        let limit = self.chunk_byte_limit;
        self.storage
            .transaction(IsolationLevel::Serializable, &mut |txn| {
                let rows = txn.row_store();
                write_parts_into(&rows, row, limit)
                    .map_err(|e| StorageError::BackendError {
                        underlying: format!("{e:?}"),
                    })
            })
            .map_err(|e| store_unavailable("basis upsert", e))
    }

    /// Transaction-scoped variant: write through the CALLER's row store so
    /// the basis parts commit atomically with sibling writes (e.g. a basis and its counts).
    /// The caller is responsible for transaction scoping.
    pub fn upsert_into(
        &self,
        row: &PersistedBasis,
        row_store: &Arc<dyn RowStore>,
    ) -> CorpusKitResult<()> {
        write_parts_into(row_store, row, self.chunk_byte_limit)
    }
}

/// Delete all existing part rows for a provider key, then insert fresh parts.
///
/// Extracted as a free function so both the transaction-wrapping `upsert`
/// and the caller-scoped `upsert_into` share the same logic.
fn write_parts_into(
    row_store: &Arc<dyn RowStore>,
    row: &PersistedBasis,
    chunk_byte_limit: usize,
) -> CorpusKitResult<()> {
    let key_pred = StoragePredicate::And(vec![
        StoragePredicate::Eq(
            Column::new("corpus_provider_basis", "model_id"),
            TypedValue::Text(row.model_id.clone()),
        ),
        StoragePredicate::Eq(
            Column::new("corpus_provider_basis", "model_version"),
            TypedValue::Text(row.model_version.clone()),
        ),
    ]);

    // Delete all existing parts for this provider key before inserting the
    // new ones. This is the "upsert by replace" pattern: since the new basis
    // may have a different number of parts than the old one, a targeted
    // upsert on part_index would leave orphaned parts from the old basis.
    row_store
        .delete("corpus_provider_basis", &key_pred)
        .map_err(|e| store_unavailable("basis write parts delete", e))?;

    // Split the basis blob into parts of at most chunk_byte_limit bytes.
    // An empty basis is stored as a single empty row (part_index 0) so that
    // `load` returns Some(PersistedBasis { basis: vec![], .. }) rather than None.
    let basis = &row.basis;
    if basis.is_empty() {
        // Single empty part row preserves the "any upsert → at least one row"
        // invariant that `load` relies on to distinguish "no basis" (zero rows)
        // from "empty basis" (one row with zero bytes).
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("model_id".into(), TypedValue::Text(row.model_id.clone()));
        values.insert("model_version".into(), TypedValue::Text(row.model_version.clone()));
        values.insert("part_index".into(), TypedValue::Int(0));
        values.insert("basis".into(), TypedValue::Blob(Vec::new()));
        values.insert("trained_at".into(), TypedValue::Timestamp(row.trained_at_secs * 1000));
        values.insert("trained_chunk_count".into(), TypedValue::Int(row.trained_chunk_count as i64));
        row_store
            .insert("corpus_provider_basis", values)
            .map_err(|e| store_unavailable("basis write parts insert empty", e))?;
        return Ok(());
    }

    // Split the blob and insert one row per chunk.
    // Each part carries the full metadata so that a load from any contiguous
    // prefix is unambiguous (though a load always reads all parts).
    for (index, chunk) in basis.chunks(chunk_byte_limit).enumerate() {
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("model_id".into(), TypedValue::Text(row.model_id.clone()));
        values.insert("model_version".into(), TypedValue::Text(row.model_version.clone()));
        values.insert("part_index".into(), TypedValue::Int(index as i64));
        values.insert("basis".into(), TypedValue::Blob(chunk.to_vec()));
        values.insert("trained_at".into(), TypedValue::Timestamp(row.trained_at_secs * 1000));
        values.insert("trained_chunk_count".into(), TypedValue::Int(row.trained_chunk_count as i64));
        row_store
            .insert("corpus_provider_basis", values)
            .map_err(|e| store_unavailable("basis write parts insert", e))?;
    }
    Ok(())
}
