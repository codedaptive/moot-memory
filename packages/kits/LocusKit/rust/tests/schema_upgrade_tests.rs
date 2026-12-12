//! The v10 → v19 → v20 → v21 → v22 → v23 → v24 → v25 ladder against a
//! schema-10 SQLite file.
//!
//! The fixture is built in `schema_10_estates.rs` from the CE v1.0.37 schema-10 declaration shape (no subject
//! trio, no kg_facts identity trio, no operationalAND, none
//! of the v16–v18 objects), stamped 10 in the ledger by opening it with a
//! version-10 declaration. Opening it again with the current LocusKit
//! schema must land at the current version with both model registries, `ssc_facts`, the
//! surviving v11–v15 deltas, and none of the retired objects.
//!
//! Failure modes pinned:
//!   1. The ladder silently re-appearing: a `distilled` column or an
//!      `adornments` table after the hop.
//!   2. A missing surviving delta: `subject`, `addedBy`, `operationalAND`.
//!   3. The refusal gate: `upgrade_path` for 18 and 11 is `Unsupported`.
//!
//! The tests live under `schema_upgrade_tests/`, one file per starting schema, plus `upgrade_path_refusal.rs` for the refusal gate; the shared
//! fixtures (the scratch database, the schema-19 shape, the column probe) are in `support.rs`.

mod support;
mod schema_10_estates;
mod lands_from_schema_19;
mod search_projection_backfill;
mod lands_from_schema_20;
mod lands_from_schema_21;
mod upgrade_path_refusal;
