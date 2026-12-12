// LocusKitSchema.swift
//
// The LocusKit storage schema, declared in pure PersistenceKit primitives: tables,
// generated columns, indices and the migration ladder.
//
//   - A fresh estate is created at the current layout in one pass. A populated
//     estate at a supported stored version receives only the migration hops above
//     that version (see `migrations` and `upgradePath(storedVersion:)`).
//
//   - The audit log lives in PersistenceKit, not as a LocusKit table. Row history
//     is the sealed-event sequence in `audit_log`; LocusKit-tier reads fold it via
//     `AuditLogFold.projectStateAt` (cookbook § 5.3).
//
//   - The bit-range functional indices (state cluster, provenance source and
//     confirmation extracts, operational capture channel) are `generatedColumns`
//     with structured GeneratedExpression bit algebra, then indexed by ordinary
//     IndexDeclaration. No index names an inline "column & mask" SQL expression.
//     The raw SQL in the LocusKitSchema files appears only inside `.custom` migration
//     operations: the two registry CREATE TABLE statements and the v23 repair.
//
//   - Reserve-space discipline. The three Int64 bitmap columns carry documented
//     bit-range headroom. The map below records which ranges are assigned and which
//     are free, so a future flag takes a bit that is already allocated and needs no
//     migration. Each persistent entity table also carries one nullable `.json`
//     `ext` column for attributes with no named column. Current code writes it for
//     tunnels (the review ledger, `TunnelReviewLedger`) and for
//     `fact_extractor_models`, and reads it back on those paths.
//
// Bitmap reservation map (low bit = 0), taken from the layout headers of
// Adjectives.swift, DrawerOperational.swift and Provenance.swift. FREE ranges are
// documented headroom; taking one is a value change, not a migration.
//
//   drawers.adjectiveBitmap (Adjectives.swift)
//     bits 0-5   state (cluster is (state >> 4) & 0x3)
//     bits 6-11  sensitivity
//     bits 12-17 exportability
//     bits 18-23 trust
//     bit  24    state-extension flag
//     bit  25    lineage-clustering flag
//     bit  26    dreaming-recalc-required flag
//     bit  27    sealed flag
//     bits 28-63 FREE
//
//   drawers.operationalBitmap (DrawerOperational.swift)
//     bits 0-5   capture channel
//     bits 6-11  content kind
//     bits 12-21 feature flags (hasAttachments through representedByVague)
//     bits 22-23 vague level
//     bit  24    state-extension flag
//     bit  25    lineage-clustering flag
//     bit  26    isAnomalous
//     bit  27    spanIndexed
//     bit  28    factsExtracted
//     bit  29    factsRejected
//     bit  30    isVaultClass
//     bit  31    everAccepted
//     bits 32-63 FREE
//
//   drawers.provenance (Provenance.swift)
//     bits 0-5   source type
//     bits 6-11  channel
//     bits 12-17 capture channel
//     bits 18-23 confirmation
//     bits 24-29 confidence
//     bits 30-35 sensitivity at capture
//     bits 36-41 enrichment status
//     bits 42-63 FREE
//
// The same headroom convention applies to the tunnel, kg_fact, and diary bitmap
// columns; see each table's comment in its `LocusKitSchema+*Table.swift`.

import Foundation
import SubstrateML
import PersistenceKit

public enum LocusKitSchema {

    /// The kit identifier recorded in PersistenceKit's migrations table.
    public static let kitID = "LocusKit"

    /// Current schema version.
    ///
    /// Version deltas:
    ///
    /// - v25: `+ snapshot_registry.physical_time`, `+ logical_count`, `+ node_id`
    ///   (int, NOT NULL DEFAULT 0): the snapshot HLC at full precision. No
    ///   backfill: a row written before the hop reads 0 in each. The table's
    ///   declaration stays PersistenceKit's `SnapshotSchema.registryTable`.
    /// - v24: `- idx_drawers_span_debt`, `- idx_kg_facts_vector_debt`,
    ///   `- idx_kg_facts_vector_holders`. Their byte-order `_bytes` counterparts
    ///   serve those reads, so the hop drops the uncollated three.
    /// - v23: `drawers.eventTime` is NOT NULL. The row's event time is the only
    ///   clock any ordering or window reads; saved time is audit-only.
    ///   `idx_drawers_eventTime` indexes it. The hop repairs a NULL event time with
    ///   the row's creation time, then rebuilds `drawers` to the constraint.
    /// - v22: `+ kg_facts.template_bitmap` (Int64, one permanent bit per template,
    ///   default 0; ADR-037).
    /// - v21: `+ kg_facts.derivation_result_id` (nullable; rows written before v21 stay NULL).
    /// - v20: `+ fact_extractor_models`, source-grounding and extractor-provenance
    ///   columns on `kg_facts`, and the rebuildable `searchProjection` fields.
    ///   Drawer bit 28 records extraction completion for the active recipe.
    /// - v19: `+ encoder_models` (the span-encoder registry: one row per model,
    ///   one active, marked by bit 0 of `is_active`), `+ drawers.ssc_facts` (the grammar-v1
    ///   fact anchors, NULL until the enrichment stage writes them), and drawer
    ///   bit 27 `spanIndexed`. The v16–v18 adornment and distilled storage is
    ///   retired here: the layout does not carry it, and the hop does not create it.
    ///
    /// Migration policy: a v10 estate traverses all seven hops, v10 → v19 → v20 →
    /// v21 → v22 → v23 → v24 → v25. An estate at 19, 20, 21, 22, 23 or 24 receives only the hops above its
    /// version. Development estates at 11–18 are brought to a supported version by
    /// the SQL surgery script, never by this ladder. `mootx01 upgrade` decides with
    /// `upgradePath(storedVersion:)` before opening the schema, so a refusal names the
    /// version and the remedy. PersistenceKit's runner also refuses when the stored
    /// version sits inside the ladder's range with no hop starting at it, so no other
    /// opener can stamp such an estate current.
    ///
    /// Versions 2–9 are folded into the base CREATE: `keys.ext`, the `nodes` table,
    /// `drawers.parent_node_id`, the erasure ledger, `tunnels.order_key`,
    /// `drawers.content_hash`, the snapshot tables, `nodes.merkle_root` and
    /// `drawers.content_fingerprint`. The hops (`LocusKitSchema+schema.swift`) start at v10.
    public static let version = 25

    /// The lowest stored schema version `mootx01 upgrade` brings to `version`,
    /// through the hops v10 → v19 → v20 → v21 → v22 → v23 → v24 → v25. CE 1.0.35 and 1.0.37
    /// shipped schema 10, the floor.
    public static let supportedUpgradeFloor = 10

    /// What an upgrade does with an estate whose LocusKit ledger row carries
    /// `storedVersion`. Read the ledger raw and call this BEFORE
    /// `Storage.open(schema:)`: the runner stamps `version` whenever no
    /// ladder entry matches, so an unsupported estate opened blind would be
    /// marked current with none of the ladder's objects in place.
    public static func upgradePath(storedVersion: Int) -> SchemaUpgradePath {
        switch storedVersion {
        case 0: return .fresh
        case supportedUpgradeFloor, 19, 20, 21, 22, 23, 24: return .upgrade(from: storedVersion)
        case version: return .current
        default: return .unsupported(found: storedVersion)
        }
    }
}
