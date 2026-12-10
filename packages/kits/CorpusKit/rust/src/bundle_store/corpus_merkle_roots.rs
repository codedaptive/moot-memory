// corpus_merkle_roots.rs: the per-corpus and estate Merkle root recompute and reads.

use super::{corpus_uuid, rollup_corpus_merkle_root, BundleStore};
use crate::error::{CorpusKitError, CorpusKitResult};
use persistence_kit::{Column, StoragePredicate, TypedValue};
use substrate_lib::merkle_hash;
use substrate_types::content_hash::ContentHash;
use substrate_types::merkle_root::MerkleRoot;

impl BundleStore {
    // ── Per-corpus Merkle root ──

    /// Recompute Merkle roots for all existing corpora.
    ///
    /// Called by `open()` and by `Corpus` open after schema migration, so a store whose
    /// chunks were written without a rollup (an estate upgraded from v2, or chunks a sync
    /// engine applied row by row) carries a root per source. Without it,
    /// `global_corpus_merkle_root` returns `MerkleRoot::EMPTY` for such an estate even though
    /// chunks exist. A source with no unscrubbed chunks gets a NULL root; newer live chunks
    /// contribute to the root even when the source also holds erasure facts.
    ///
    /// Idempotent in stored values: each source's root is recomputed and upserted.
    pub(crate) fn recompute_all_corpus_merkle_roots(&self) -> CorpusKitResult<()> {
        let source_ids = self.all_source_ids(None)?;
        for source_id in source_ids {
            rollup_corpus_merkle_root(&source_id, self.storage.row_store().as_ref())?;
        }
        Ok(())
    }

    /// Returns the current per-corpus Merkle root for the given source.
    /// Returns `MerkleRoot::EMPTY` if the corpus has no metadata row yet.
    pub fn corpus_merkle_root(&self, source_id: &str) -> CorpusKitResult<MerkleRoot> {
        let predicate = StoragePredicate::Eq(
            Column::new("corpus_metadata", "source_id"),
            TypedValue::Text(source_id.to_string()),
        );
        let rows = self
            .storage
            .row_store()
            .query("corpus_metadata", Some(&predicate), &[], Some(1), None)
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        match rows.first() {
            Some(row) => match row.get("merkle_root") {
                Some(TypedValue::Blob(data)) if data.len() == 32 => {
                    let mut bytes = [0u8; 32];
                    bytes.copy_from_slice(data);
                    Ok(MerkleRoot::new(bytes))
                }
                _ => Ok(MerkleRoot::EMPTY),
            },
            None => Ok(MerkleRoot::EMPTY),
        }
    }

    /// Returns the estate-level corpus Merkle root — the interior hash
    /// over all per-corpus roots. Returns `MerkleRoot::EMPTY` when no
    /// corpora exist.
    pub fn global_corpus_merkle_root(&self) -> CorpusKitResult<MerkleRoot> {
        let rows = self
            .storage
            .row_store()
            .query("corpus_metadata", None, &[], None, None)
            .map_err(|e| CorpusKitError::StoreUnavailable(e.to_string()))?;
        let mut child_hashes: Vec<([u8; 16], ContentHash)> = Vec::new();
        for row in &rows {
            let source_id = match row.get("source_id") {
                Some(TypedValue::Text(s)) => s.clone(),
                _ => continue,
            };
            let c_uuid = corpus_uuid(&source_id);
            let root_bytes = match row.get("merkle_root") {
                Some(TypedValue::Blob(data)) if data.len() == 32 => {
                    let mut bytes = [0u8; 32];
                    bytes.copy_from_slice(data);
                    bytes
                }
                _ => *MerkleRoot::EMPTY.bytes(),
            };
            child_hashes.push((*c_uuid.as_bytes(), ContentHash::new(root_bytes)));
        }
        Ok(merkle_hash::interior(&child_hashes))
    }
}
