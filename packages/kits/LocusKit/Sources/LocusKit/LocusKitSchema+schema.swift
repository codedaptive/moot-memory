// LocusKitSchema+schema.swift: one function of 169 lines (declaration to closing brace; 174 with its doc comment); stays whole under the small-files conversion's no-logic-change rule.

import Foundation
import SubstrateML
import PersistenceKit

extension LocusKitSchema {
    /// The complete LocusKit schema as a PersistenceKit declaration.
    /// `Storage.open(schema:)` creates every table, generated column,
    /// and index from this single value. No trigger declarations are
    /// present; trigger-like behaviour (e.g. audit log rows) is
    /// implemented in Swift at the verb layer.
    public static var schema: SchemaDeclaration {
        SchemaDeclaration(
            kitID: kitID,
            version: version,
            tables: [
                drawersTable,
                tunnelsTable,
                diaryTable,
                manifestTable,
                kgFactsTable,
                proposalsTable,
                associationsTable,
                learnedReferencesTable,
                sourceCatalogTable,
                nodeBundlesTable,
                containerFingerprintsTable,
                recallTraceTable,
                keysTable,
                nodesTable,
                ErasureLedgerSchema.ledgerTable,
                SnapshotSchema.registryTable,
                SnapshotSchema.attestationsTable,
                // The span-encoder registry (Encoder Rerank Program, v19).
                encoderModelsTable,
                // Distilled Fact Extraction provider/model registry (v20).
                factExtractorModelsTable,
            ],
            indices: indices,
            migrations: [
                // Seven hops: v10 → v19, v19 → v20, v20 → v21, v21 → v22, v22 → v23,
                // v23 → v24 and v24 → v25. A v10 estate traverses all seven. An estate at
                // 19, 20, 21, 22, 23 or 24 receives only the hops above it. Every operation is idempotent:
                // addColumn skips a present column, the DDL is CREATE ... IF NOT
                // EXISTS, addIndex is IF NOT EXISTS, dropIndex is IF EXISTS, and a
                // rebuild of a table already at its declaration changes nothing. A fresh
                // estate is created at the current layout before the ladder replays, so a
                // hop changes nothing where the declared layout already holds what it adds;
                // the v24 → v25 hop adds the three snapshot HLC columns wherever they are
                // absent: every populated v24 estate, and a fresh estate whose registry
                // declaration does not list them. Supported populated estates are
                // at 10, 19, 20, 21, 22, 23 or 24; no other stored version is upgraded here (see `upgradePath(storedVersion:)`).
                Migration(fromVersion: 10, toVersion: 19, operations: [
                    // v11: AND-aggregate on container_fingerprints. Default -1
                    // (AND identity, all bits set) so an empty container never
                    // falsely satisfies an AND-check before the first
                    // rebuildAll; the table is derived and recomputed at open.
                    .addColumn(table: "container_fingerprints",
                               column: .bitmap("operationalAND", default: Int64(-1))),
                    // v12: the subject trio. All nullable, no backfill — NULL
                    // `subject` is the backfill-eligibility predicate, so
                    // pre-v12 rows are subject debt, not a data migration.
                    .addColumn(table: "drawers", column: .text("subject", nullable: true)),
                    .addColumn(table: "drawers", column: .text("subject_pipeline_version", nullable: true)),
                    .addColumn(table: "drawers", column: .timestamp("subject_at", nullable: true)),
                    // v13: the kg_facts identity trio, NOT NULL DEFAULT '' so a
                    // locally-filed, unanchored fact writes empty values in each. The
                    // data move, which fills these columns from the pre-v13
                    // sourceDrawerID values, is KGFactIdentityBackfill, run only by
                    // `mootx01 upgrade`, never a schema operation.
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "addedBy", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "foreignSourceKey", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "foreignRecordID", type: .text, nullable: false, defaultValue: .text(""))),
                    // v14: idx_drawers_filedAt — serves the two drawer reads
                    // ordered by filedAt ascending: the training-corpus ID read
                    // (`activeCorpusContentIDs`) and the consolidation candidate
                    // scan (`drawersEligibleForConsolidation`). Without it SQLite
                    // sorts every matching row before applying the limit. The
                    // recall scan orders by eventTime (idx_drawers_eventTime).
                    .addIndex(IndexDeclaration(
                        name: "idx_drawers_filedAt",
                        table: "drawers",
                        columns: ["filedAt"])),
                    // v15: recall_trace lane-attribution trio. Nullable TEXT,
                    // no backfill — NULL is the correct value for rows written
                    // before attribution existed; no query text is stored
                    // (privacy ruling).
                    .addColumn(table: "recall_trace", column: .text("door", nullable: true)),
                    .addColumn(table: "recall_trace", column: .text("composition", nullable: true)),
                    .addColumn(table: "recall_trace", column: .text("laneRanks", nullable: true)),
                    // v19: the span-encoder registry. CREATE TABLE IF NOT EXISTS
                    // through .custom, so the hop is a no-op when the declared-table
                    // pass has already created it. SQLite and PostgreSQL strings are
                    // identical. Mirrors `encoderModelsTable`.
                    .custom(sqlite: encoderModelsDDL, postgresql: encoderModelsDDL),
                    // v19: ssc_facts — NULL on every existing row, which is the
                    // enrichment stage's "needs facts" predicate; no backfill.
                    .addColumn(table: "drawers", column: .text("ssc_facts", nullable: true)),
                ]),
                Migration(fromVersion: 19, toVersion: 20, operations: [
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "evidenceQuote", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "evidenceStart", type: .int, nullable: false, defaultValue: .int(-1))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "evidenceEnd", type: .int, nullable: false, defaultValue: .int(-1))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "evidenceStartUTF8Byte", type: .int, nullable: false, defaultValue: .int(-1))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "evidenceEndUTF8Byte", type: .int, nullable: false, defaultValue: .int(-1))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "sourceDigest", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "extractorProviderID", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "extractorModelID", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "extractorModelVersion", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "extractionSchemaVersion", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "searchProjection", type: .text, nullable: false, defaultValue: .text(""))),
                    .addColumn(table: "kg_facts", column: ColumnDeclaration(
                        name: "searchProjectionVersion", type: .text, nullable: false, defaultValue: .text(""))),
                    .custom(sqlite: factExtractorModelsDDL, postgresql: factExtractorModelsDDL),
                ]),
                Migration(fromVersion: 20, toVersion: 21, operations: [
                    .addColumn(table: "kg_facts", column: .text("derivation_result_id", nullable: true)),
                ]),
                // v22 (ADR-037): the template mask. NOT NULL DEFAULT 0, so
                // every existing fact reads "no template recorded"; facts are
                // not rewritten and gain bits only when re-mined.
                Migration(fromVersion: 21, toVersion: 22, operations: [
                    .addColumn(table: "kg_facts", column: .bitmap("template_bitmap")),
                ]),
                Migration(fromVersion: 22, toVersion: 23, operations: [
                    // v23 (event time). (a) Repair: a row with no event time takes its
                    // creation time. `mootx01 upgrade` counts those rows before the hop
                    // and logs the count; the upgrade never refuses over them.
                    .custom(sqlite: eventTimeRepairSQL, postgresql: eventTimeRepairSQL),
                    // (b) The column is NOT NULL from here on: the declared layout
                    // carries the constraint and the rebuild brings an existing
                    // table to it (SQLite has no ALTER COLUMN; see
                    // SchemaOperation.rebuildTable). Idempotent on a fresh estate.
                    .rebuildTable(name: "drawers"),
                    // (c) Every ordering and window reads event time, so it is indexed,
                    // as filedAt is.
                    .addIndex(IndexDeclaration(
                        name: "idx_drawers_eventTime",
                        table: "drawers",
                        columns: ["eventTime"])),
                ]),
                // v24: drop the three uncollated debt indices the `_bytes`
                // byte-order indices replaced. They are no longer declared, and
                // nothing drops an undeclared index. DROP INDEX IF EXISTS, so the
                // hop is a no-op on a fresh estate, which never had them.
                Migration(fromVersion: 23, toVersion: 24, operations: [
                    .dropIndex(name: "idx_drawers_span_debt"),
                    .dropIndex(name: "idx_kg_facts_vector_debt"),
                    .dropIndex(name: "idx_kg_facts_vector_holders"),
                ]),
                // v25: the snapshot HLC at full precision (PERSISTENCEKIT_SPEC B-28).
                // Explicit addColumn, so the hop does not depend on which columns
                // PersistenceKit's `SnapshotSchema.registryTable` lists. addColumn skips
                // a present column: idempotent, and a no-op where the declaration
                // already has them. No backfill: a pre-hop row reads 0 in each.
                Migration(fromVersion: 24, toVersion: 25, operations: [
                    .addColumn(table: "snapshot_registry", column: ColumnDeclaration(
                        name: "physical_time", type: .int, nullable: false, defaultValue: .int(0))),
                    .addColumn(table: "snapshot_registry", column: ColumnDeclaration(
                        name: "logical_count", type: .int, nullable: false, defaultValue: .int(0))),
                    .addColumn(table: "snapshot_registry", column: ColumnDeclaration(
                        name: "node_id", type: .int, nullable: false, defaultValue: .int(0))),
                ]),
            ]
        )
    }
}
