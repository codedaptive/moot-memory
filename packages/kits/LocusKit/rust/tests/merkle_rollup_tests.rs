//! Integration tests for the Merkle rollup.
//!
//! Covers: direct rollup cascade (bypassing capture verb), on-demand
//! leaf hash for pre-existing data without content_hash, graceful
//! return when the rollup encounters a missing parent chain, and the
//! batched and lineage-expunge rollups leaving the full recompute's roots.
//!
//! The tests live under `merkle_rollup_tests/`: `rollup_cascade.rs` holds the
//! direct cascade and the missing-room return, `on_demand_leaf_hash.rs` the leaf
//! hash, and `batched_rollup.rs` the batched and lineage-expunge rollups;
//! `support.rs` holds the scratch database and estate helpers they share.

mod support;
mod rollup_cascade;
mod on_demand_leaf_hash;
mod batched_rollup;
