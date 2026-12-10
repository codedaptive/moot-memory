//! Estate-storage persistence for the inverted index.
//!
//! Architecture spec §4.4 requires the inverted index to persist, so it is not rebuilt from
//! scratch each startup at scale. The postings live in the estate tables.
//!
//! Schema (two tables, declared by
//! `crate::schema_profile::inverted_index_declaration`):
//!   iix_termfreqs  — (term TEXT, item_id TEXT, freq INTEGER) PRIMARY KEY (term, item_id)
//!   iix_doclens    — (item_id TEXT PRIMARY KEY, length INTEGER)
//!
//! The tables live in the estate database and every read and write goes
//! through the estate `Storage`, never through a connection of this store's
//! own. SQLite admits one writer per file. The estate storage serializes all
//! of its writers on its one connection through its transaction coordinator,
//! which waits without a timeout. A second connection on the same file would be
//! arbitrated only by SQLite's busy timeout, which a long keyword write batch can
//! outlast, failing the estate's other writers with SQLITE_BUSY.

mod bulk_maintenance;
mod document_writes;
mod index_load;
mod index_query;
mod ingest_postings_shard;
mod store_open;

use crate::engine::bm25_weighting::BM25Parameters;
use crate::engine::inverted_index::InvertedIndex;
use persistence_kit::Storage;
use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};

pub use ingest_postings_shard::IngestPostingsShard;

/// The built index, the BM25 parameters it was built with, and its term
/// mapping.
type CachedIndex = (BM25Parameters, InvertedIndex, HashMap<String, u32>);

// MARK: — InvertedIndexStore

/// Estate-storage persistence for the inverted index.
///
/// Persists term frequencies and document lengths in the estate database.
/// Builds the BM25-weighted `InvertedIndex` on demand and caches it between
/// mutations.
///
/// Writes: `index` and `remove` run in a transaction of their own; `index_into`
/// joins the caller's open transaction (`txn.row_store()`), so a batch of
/// documents commits once together with the caller's other rows.
///
/// Thread-safety: the estate storage serializes the writes; the internal
/// `Mutex` guards only the built-index cache.
pub struct InvertedIndexStore {
    storage: Arc<dyn Storage>,
    cached: Mutex<Option<CachedIndex>>,
    /// Bumped by every mutation. A query snapshots it before loading the
    /// tables and caches the index it built only if no mutation landed while
    /// it was loading; otherwise the next query rebuilds.
    generation: AtomicU64,
    /// Count of transactions this store committed itself: one per `index`,
    /// `index_batch`, `remove` and `clear_all` call. Writes through `index_into` commit with
    /// the caller's transaction and are not counted. Read by tests; never
    /// consulted by production logic.
    durable_commits: AtomicU64,
}
