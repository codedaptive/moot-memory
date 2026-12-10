//! Engine types for CorpusKit.
//!
//! - `sparse_types`: canonical sparse and fusion types (`ImpactPosting`, `SparseHit`,
//!   `LaneTag`, `FusedHit`). New fields go here, not into a lane-local copy.
//! - `inverted_index`, `bm25_weighting`, `inverted_index_store`: weighted impact-ordered
//!   inverted index with WAND / Block-Max WAND exact top-k retrieval. BM25 is one impact
//!   weighting scheme.
//! - `fusion`: generalized Reciprocal Rank Fusion over arbitrary per-lane ranked inputs.
//!   `fusion::fuse` is the primary entry point; `fusion::fuse_scored` is a convenience
//!   wrapper. `hybrid_recall` routes its fusion through this module.

pub mod sparse_types;
pub mod inverted_index;
pub mod bm25_weighting;
pub mod inverted_index_store;
pub mod fusion;
pub(crate) mod ingest_accounting_schema;

// Sparse and fusion types.
pub use sparse_types::{FusedHit, ImpactPosting, LaneTag, SparseHit};
// Inverted index and BM25 weighting types.
pub use inverted_index::{Algorithm, InvertedIndex, QUANT_SCALE, BLOCK_SIZE};
pub use bm25_weighting::{BM25Parameters, BM25Weighting, TermFreqTable, quantize_impact};
pub use inverted_index_store::InvertedIndexStore;
// Fusion entry points.
pub use fusion::{fuse, fuse_scored};
