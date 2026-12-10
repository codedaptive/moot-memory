// trained_chunk_count.rs: `BasisStore::trained_chunk_count`, the first part's count without the blob.

use super::{decode_trained_at_secs, BasisStore};
use crate::error::CorpusKitResult;
use crate::store_unavailable::store_unavailable;
use persistence_kit::{Column, OrderClause, StoragePredicate, TypedValue};

impl BasisStore {
    /// The `trained_chunk_count` of the persisted basis for a provider key, or
    /// `None` when no usable basis is stored. Reads ONLY the first part row's
    /// metadata columns (a column-projected, `LIMIT 1` query that excludes the
    /// `basis` blob), so the cost is independent of the basis size.
    ///
    /// Answers exactly what `load(..).map(|b| b.trained_chunk_count)` answers
    /// for a well-formed basis. `trained_chunk_count` is already stored
    /// identically on every part row, so no schema change or migration is
    /// needed: an estate saved by any earlier build answers the same way. A
    /// first row whose `trained_at` or `trained_chunk_count` is missing or
    /// malformed yields `None`, as `load` does. (Unlike `load`, a malformed
    /// `basis` column on a later part is not detected — reading it would defeat
    /// the purpose.)
    ///
    /// Use this wherever only the count or the presence of a basis is needed
    /// (drain status, growth gates, bootstrap checks); `load` is for callers
    /// that need the blob itself.
    pub fn trained_chunk_count(
        &self,
        model_id: &str,
        model_version: &str,
    ) -> CorpusKitResult<Option<usize>> {
        let predicate = StoragePredicate::And(vec![
            StoragePredicate::Eq(
                Column::new("corpus_provider_basis", "model_id"),
                TypedValue::Text(model_id.to_string()),
            ),
            StoragePredicate::Eq(
                Column::new("corpus_provider_basis", "model_version"),
                TypedValue::Text(model_version.to_string()),
            ),
        ]);
        // Ascending part_index + LIMIT 1 selects the same "first part row"
        // `load` takes its metadata from. The projection omits `basis`.
        let order_by = [OrderClause::ascending(Column::new(
            "corpus_provider_basis",
            "part_index",
        ))];
        let rows = self
            .storage
            .row_store()
            .query_projected(
                "corpus_provider_basis",
                &["model_id", "model_version", "part_index", "trained_at", "trained_chunk_count"],
                Some(&predicate),
                &order_by,
                Some(1),
                None,
            )
            .map_err(|e| store_unavailable("basis trained chunk count", e))?;
        let Some(first) = rows.first() else {
            return Ok(None);
        };
        if decode_trained_at_secs(first.get("trained_at")).is_none() {
            return Ok(None);
        }
        match first.get("trained_chunk_count") {
            Some(TypedValue::Int(i)) => Ok(Some(*i as usize)),
            _ => Ok(None),
        }
    }
}
