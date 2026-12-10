// rollup_corpus_merkle_root.rs: `rollup_corpus_merkle_root` and its scrubbed-row rule.

use crate::error::{CorpusKitError, CorpusKitResult};
use persistence_kit::{Column, RowStore, StoragePredicate, StorageRow, TypedValue};
use std::collections::BTreeMap;
use substrate_lib::merkle_hash;
use substrate_types::content_hash::ContentHash;
use uuid::Uuid;

/// True when a chunk row is scrubbed: `text` is "" and `content_hash` is NULL or absent. A
/// pre-v3 row (no hash, text present) is not scrubbed, nor is a chunk whose text is empty but
/// whose hash was written.
fn is_scrubbed(row: &StorageRow) -> bool {
    matches!(row.get("text"), Some(TypedValue::Text(t)) if t.is_empty())
        && matches!(row.get("content_hash"), None | Some(TypedValue::Null))
}

/// Recompute the Merkle root for one corpus (source_id) from the content_hashes of its
/// unscrubbed chunks and store it in `corpus_metadata` via upsert, through `rows`.
///
/// Scrubbed rows (`is_scrubbed`) are left out: an erased chunk has no leaf. When no
/// unscrubbed chunk remains, `merkle_root` is stored NULL, so a fully erased source has no
/// root on any device and after any reopen, and a source re-ingested after its erasure has
/// the root of its new chunks only. For an unscrubbed chunk without a stored content_hash
/// (pre-v3 data), a leaf hash is computed on demand from the chunk text. Called after every
/// insert batch for each affected source_id, through the insert's row store `rows` (a
/// transaction block's, so the chunks it just wrote are visible), and after every scrub.
pub(crate) fn rollup_corpus_merkle_root(source_id: &str, rows: &dyn RowStore) -> CorpusKitResult<()> {
    let predicate = StoragePredicate::Eq(
        Column::new("chunks", "source_id"),
        TypedValue::Text(source_id.to_string()),
    );
    let chunk_rows = rows
        .query("chunks", Some(&predicate), &[], None, None)
        .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;

    let mut child_hashes: Vec<([u8; 16], ContentHash)> = Vec::new();
    for row in chunk_rows.iter().filter(|row| !is_scrubbed(row)) {
        let chunk_id = match row.get("id") {
            Some(TypedValue::Uuid(u)) => *u,
            Some(TypedValue::Text(s)) => match Uuid::parse_str(s) {
                Ok(u) => u,
                Err(_) => continue,
            },
            _ => continue,
        };

        let content_hash = match row.get("content_hash") {
            Some(TypedValue::Blob(data)) if data.len() == 32 => {
                let mut bytes = [0u8; 32];
                bytes.copy_from_slice(data);
                ContentHash::new(bytes)
            }
            _ => {
                // No stored hash (pre-v3 row) — compute on-demand.
                let text = match row.get("text") {
                    Some(TypedValue::Text(t)) => t.as_bytes().to_vec(),
                    _ => Vec::new(),
                };
                merkle_hash::leaf(chunk_id.as_bytes(), &text, &[])
            }
        };
        child_hashes.push((*chunk_id.as_bytes(), content_hash));
    }

    let root = if child_hashes.is_empty() {
        TypedValue::Null
    } else {
        TypedValue::Blob(merkle_hash::interior(&child_hashes).bytes().to_vec())
    };
    let mut values = BTreeMap::new();
    values.insert("source_id".into(), TypedValue::Text(source_id.to_string()));
    values.insert("merkle_root".into(), root);
    rows
        .upsert("corpus_metadata", values, &["source_id".to_string()])
        .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;

    Ok(())
}
