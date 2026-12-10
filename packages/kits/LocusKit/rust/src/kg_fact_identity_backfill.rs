//! kg_fact_identity_backfill.rs
//!
//! One-shot, re-runnable backfill that moves `kg_facts.sourceDrawerID` values written
//! before the identity columns existed into the identity column each value actually
//! belongs in (`addedBy`, `foreignSourceKey`, `foreignRecordID`).
//!
//! Run ONLY by `mootx01 upgrade`, the sole migration vehicle: no detection or prompting
//! lives in serve, install, the App or an MCP tool.
//!
//! Design invariant:
//!
//!   EVERY FAILURE PATH LEAVES A WORKING ESTATE AT THE CANONICAL PATH.
//!
//! Met without a clone → verify → swap shape because a column backfill
//! has no half-written-file hazard: every move is one per-row UPDATE
//! that sets the target column and clears `sourceDrawerID` together, so
//! each row is always in exactly one of two readable shapes and the
//! palace dedup anchor serves both (its fallback ladder reads
//! `foreign_record_id` then `source_drawer_id` when earlier columns are
//! empty). A crash mid-run is completed by the next run; a second run
//! over a migrated estate changes nothing because migrated rows leave
//! the scan set and class-A inheritance only fires on the all-zero
//! pre-identity-column bitmap shape.
//!
//! Classification is deterministic, never heuristic: a value moves only
//! when EXACTLY ONE of the four evidence rules matches. Zero matches or
//! multiple matches leave the row in place, counted — a misfiled
//! identity is worse than an unmigrated one, because the unmigrated one
//! is still findable.

use std::collections::{BTreeMap, HashMap, HashSet};

use persistence_kit::predicate::StoragePredicate;
use persistence_kit::storage::Storage;
use persistence_kit::types::{Column, StorageRow, TypedValue};
use uuid::Uuid;

use crate::error::LocusKitError;
use crate::schema::schema;

mod kg_fact_identity_backfill_report;
mod known_host_identities;
mod run;
mod fact_id_predicate;
mod text_value;
mod bitmap_value;

pub use kg_fact_identity_backfill_report::KGFactIdentityBackfillReport;
pub use known_host_identities::KNOWN_HOST_IDENTITIES;
pub use run::run;
use fact_id_predicate::fact_id_predicate;
use text_value::text_value;
use bitmap_value::bitmap_value;

#[cfg(test)]
mod tests;
