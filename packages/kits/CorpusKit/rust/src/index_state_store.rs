// index_state_store.rs: the module index of the revision, digest and cursor checkpoint lane.
//! The revision, digest and cursor checkpoint lane.
//!
//! v2 (bitmap adoption): adds `operational_bitmap BITMAP NOT NULL DEFAULT 0`
//! and the `corpus_bitmap_generation` singleton table for the global
//! basis-generation counter. See `index_state_operational.rs` for the
//! full bit layout and registry.
//!
//! v3 added `composition_policy TEXT NOT NULL DEFAULT ''`: the index
//! composition policy id, a knob that retired when every id came to compose
//! the same document. v4 drops the column. Populated estates reach v4 only
//! through the GLK 1.5 → 1.6 migration capsule, which `mootx01 upgrade` runs
//! (the composite estate declarations carry no migrations); a fresh estate is
//! created without the column.

mod active_reads;
mod basis_generation;
mod bitmap_updates;
mod checkpoint_writes;
mod corpus_index_state;
mod corpus_index_state_store;
mod decode;
mod deletions;
mod schema_declaration;
mod shared_rows_retained_predicate;
mod state_reads;
mod tombstone_reads;

pub use corpus_index_state::CorpusIndexState;
pub use corpus_index_state_store::CorpusIndexStateStore;
pub(crate) use shared_rows_retained_predicate::shared_rows_retained_predicate;

/// The partial-index declaration test. Lives in `index_state_store/shared_rows_retained_declaration.rs`.
#[cfg(test)]
mod shared_rows_retained_declaration;
