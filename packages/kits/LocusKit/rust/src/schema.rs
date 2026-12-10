//! LocusKit storage schema.
//!
//! Declares the LocusKit schema as a single `SchemaDeclaration` over
//! `persistence-kit` primitives — tables, columns, generated columns,
//! append-only flags, indices. A fresh estate is created at the current layout.
//! A populated estate at a supported version is brought forward by the upgrade
//! ladder (see `SCHEMA_VERSION`); every ladder operation is idempotent.
//!
//! Each persistent entity carries one nullable `.json` `ext` forward-compat
//! column. The `keys` table's `ext` is never written and never read: no code
//! path writes the table.
//!
//! ## Bitmap reservation map (low bit = 0)
//!
//! Ranges marked FREE are documented headroom; consuming one is a value
//! change, not a migration.
//!
//! ```text
//! drawers.adjective_bitmap (Adjectives.swift / adjectives.rs)
//!   bits 0–3   state cluster (State raw 0..15)        ASSIGNED
//!   bits 4–6   sensitivity axis                       ASSIGNED
//!   bits 7–9   exportability axis                     ASSIGNED
//!   bits 10–11 trust axis                             ASSIGNED
//!   bits 12–63 FREE (52 bits headroom)
//!
//! drawers.operational_bitmap (drawer_operational.rs)
//!   bits 0–5   capture channel                        ASSIGNED
//!   bits 6–11  content kind                           ASSIGNED
//!   bits 12–23 feature flags (bit 19 retained, no writer at v19;
//!              bits 20–23 vague tier)                 ASSIGNED
//!   bit  24    state_extension                        ASSIGNED
//!   bit  25    lineage_clustering                     ASSIGNED
//!   bit  26    is_anomalous                           ASSIGNED
//!   bit  27    span_indexed (Encoder Rerank Program)  ASSIGNED
//!   bit  28    facts_extracted                        ASSIGNED
//!   bit  29    facts_rejected                         ASSIGNED
//!   bit  30    is_vault_class (vault import)          ASSIGNED
//!   bits 31–63 FREE (33 bits headroom)
//!
//! drawers.provenance
//!   bits 0–3   source type                            ASSIGNED
//!   bits 4–6   confirmation                           ASSIGNED
//!   bits 7–63  FREE (57 bits headroom)
//! ```
//!
//! The same headroom convention applies to the tunnel, kg_fact, and
//! diary bitmap columns; see each table's section comment.

use persistence_kit::generated_column::{GeneratedColumn, GeneratedExpression};
use persistence_kit::predicate::StoragePredicate;
use persistence_kit::schema::{
    ColumnDeclaration, IndexCollation, IndexDeclaration, Migration, SchemaDeclaration,
    SchemaOperation, TableDeclaration,
};
use persistence_kit::types::{Column, ColumnType, TypedValue};

mod associations_table;
mod container_fingerprints_table;
mod declaration;
mod diary_table;
mod drawers_table;
mod encoder_models_table;
mod erasure_ledger_table;
mod event_time_repair_sql;
mod fact_extractor_models_table;
mod indices;
mod keys_table;
mod kg_facts_table;
mod kit_id;
mod learned_references_table;
mod manifest_table;
mod node_bundles_table;
mod nodes_table;
mod proposals_table;
mod recall_trace_table;
mod schema_upgrade_path;
mod schema_version;
mod snapshot_attestations_table;
mod snapshot_registry_table;
mod source_catalog_table;
mod supported_upgrade_floor;
mod tunnels_table;
mod upgrade_path;

pub use declaration::schema;
pub use event_time_repair_sql::EVENT_TIME_REPAIR_SQL;
pub use keys_table::keys_table;
pub use kit_id::KIT_ID;
pub use schema_upgrade_path::SchemaUpgradePath;
pub use schema_version::SCHEMA_VERSION;
pub use supported_upgrade_floor::SUPPORTED_UPGRADE_FLOOR;
pub use upgrade_path::upgrade_path;

use associations_table::associations_table;
use container_fingerprints_table::container_fingerprints_table;
use diary_table::diary_table;
use drawers_table::drawers_table;
use encoder_models_table::encoder_models_table;
use erasure_ledger_table::erasure_ledger_table;
use fact_extractor_models_table::fact_extractor_models_table;
use indices::indices;
use kg_facts_table::kg_facts_table;
use learned_references_table::learned_references_table;
use manifest_table::manifest_table;
use node_bundles_table::node_bundles_table;
use nodes_table::nodes_table;
use proposals_table::proposals_table;
use recall_trace_table::recall_trace_table;
use snapshot_attestations_table::snapshot_attestations_table;
use snapshot_registry_table::snapshot_registry_table;
use source_catalog_table::source_catalog_table;
use tunnels_table::tunnels_table;

#[cfg(test)]
mod tests;
