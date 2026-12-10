// scrub_source_in.rs: the hard-delete scrub: `scrub_source_in` and the store's `scrub_text` and `scrub_covered` over it.

use super::{rollup_corpus_merkle_root, BundleStore};
use crate::error::CorpusKitResult;
use crate::store_unavailable::store_unavailable;
use persistence_kit::{Column, RowStore, StoragePredicate, TypedValue};
use std::collections::BTreeMap;
use substrate_types::hlc::HLC;

impl BundleStore {
    // ── Hard-delete erasure ──

    /// Scrub every chunk belonging to `source_id`: `text` becomes "" and `content_hash`
    /// becomes NULL (a hash of destroyed text would confirm a guess at it, S-218 item 5), and
    /// the source's `corpus_metadata.merkle_root` is recomputed by the scrubbed-row rule of
    /// `rollup_corpus_merkle_root`, so it is NULL once no unscrubbed chunk remains.
    ///
    /// The writes go through the storage's plain row store, so they are observed like any
    /// local write. Returns the number of chunk rows scrubbed.
    pub fn scrub_text(&self, source_id: &str) -> CorpusKitResult<usize> {
        scrub_source_in(self.storage.row_store().as_ref(), source_id, None)
    }

    /// The bounded scrub: as `scrub_text`, but only the chunks of `source_id` covered by
    /// `erasure` (chunk stamp at or before it, on physical time, logical count, node). A
    /// chunk whose stamp columns cannot be read counts as covered. `Corpus::expunge` and the
    /// inbound seam apply the same rule inside their own transactions (`scrub_source_in`).
    /// Returns the number of chunk rows scrubbed.
    pub fn scrub_covered(&self, source_id: &str, erasure: HLC) -> CorpusKitResult<usize> {
        scrub_source_in(self.storage.row_store().as_ref(), source_id, Some(erasure))
    }
}

/// Scrub the chunks of `source_id` through `rows` and recompute the source's root. `erasure`
/// bounds the scrub to chunks stamped at or before it (a chunk whose stamp columns cannot be
/// read counts as covered, so an unreadable stamp never keeps erased text); `None` scrubs
/// every chunk of the source. A scrubbed chunk has `text` "" and `content_hash` NULL; every
/// other column is unchanged. Returns the number of rows the update matched.
pub(crate) fn scrub_source_in(rows: &dyn RowStore, source_id: &str, erasure: Option<HLC>) -> CorpusKitResult<usize> {
    let predicate = StoragePredicate::Eq(
        Column::new("chunks", "source_id"),
        TypedValue::Text(source_id.to_string()),
    );
    let held = rows
        .query_projected("chunks", &["id", "physical_time", "logical_count", "node_id"], Some(&predicate), &[], None, None)
        .map_err(|e| store_unavailable("scrub source read", e))?;
    let covered: Vec<TypedValue> = held
        .iter()
        .filter(|row| match (erasure, crate::erasure_store::row_stamp(&row.values)) {
            (None, _) | (Some(_), None) => true,
            (Some(erasure), Some(stamp)) => stamp <= erasure,
        })
        .filter_map(|row| row.get("id").cloned())
        .collect();
    let mut set = BTreeMap::new();
    set.insert("text".to_string(), TypedValue::Text(String::new()));
    set.insert("content_hash".to_string(), TypedValue::Null);
    let scrubbed = persistence_kit::update_in_chunks(
        rows,
        "chunks",
        &set,
        &Column::new("chunks", "id"),
        &covered,
        None,
    )
    .map_err(|e| store_unavailable("scrub source update", e))?;
    rollup_corpus_merkle_root(source_id, rows)?;
    Ok(scrubbed)
}
