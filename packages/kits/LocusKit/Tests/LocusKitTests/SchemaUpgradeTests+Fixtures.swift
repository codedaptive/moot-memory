// SchemaUpgradeTests+Fixtures.swift
//
// The schema-10 and schema-19 declarations SchemaUpgradeTests stamps its fixture files with.

import Testing
import Foundation
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

extension SchemaUpgradeTests {

    /// The schema-10 shape of the tables the hop touches (CE v1.0.37
    /// `LocusKitSchema.swift`): drawers through `content_fingerprint`,
    /// kg_facts without the identity trio, container_fingerprints without
    /// `operationalAND`.
    static let schema10 = SchemaDeclaration(
        kitID: "LocusKit",
        version: 10,
        tables: [
            TableDeclaration(name: "drawers", columns: [
                .text("id"), .text("content"), .text("parent_node_id"),
                .text("sourceFile", nullable: true), .int("chunkIndex", nullable: true),
                .text("addedBy"), .timestamp("filedAt"), .timestamp("eventTime", nullable: true),
                .text("embeddingModelID"), .timestamp("tombstonedAt", nullable: true),
                .text("removedByBatch", nullable: true),
                .bitmap("provenance"), .bitmap("adjectiveBitmap"), .bitmap("operationalBitmap"),
                ColumnDeclaration(name: "lineageID", type: .text, nullable: false, defaultValue: .text("")),
                ColumnDeclaration(name: "udcCode", type: .text, nullable: false, defaultValue: .text("")),
                .text("udcFacets", nullable: true), .text("wikidataQID", nullable: true),
                .text("wikidataQidsSecondary", nullable: true), .json("ext", nullable: true),
                .text("keyID", nullable: true), .blob("content_hash", nullable: true),
                .blob("content_fingerprint", nullable: true),
            ], primaryKey: ["id"],
            // The four drawers projections the v10 DDL created.
            generatedColumns: [
                GeneratedColumn(
                    name: "g_state_cluster",
                    type: .int,
                    expression: .bitAnd(.column("adjectiveBitmap"), .literal(0x3F))
                ),
                GeneratedColumn(
                    name: "g_provenance_source",
                    type: .int,
                    expression: .bitAnd(.column("provenance"), .literal(0xF))
                ),
                GeneratedColumn(
                    name: "g_provenance_confirmation",
                    type: .int,
                    expression: .bitAnd(.shiftRight(.column("provenance"), 4), .literal(0x7))
                ),
                GeneratedColumn(
                    name: "g_operational_channel",
                    type: .int,
                    expression: .bitAnd(.column("operationalBitmap"), .literal(0xF))
                ),
            ]),
            TableDeclaration(name: "kg_facts", columns: [
                .text("id"), .text("subject"), .text("predicate"), .text("object"),
                .text("sourceDrawerID"), .bitmap("adjectiveBitmap"), .bitmap("operationalBitmap"),
                .bitmap("provenanceBitmap"), .timestamp("filedAt"), .json("ext", nullable: true),
            ], primaryKey: ["id"],
            // The kg_facts state projection the v10 DDL created.
            generatedColumns: [
                GeneratedColumn(
                    name: "g_state_cluster",
                    type: .int,
                    expression: .bitAnd(.column("adjectiveBitmap"), .literal(0x3F))
                ),
            ]),
            TableDeclaration(name: "container_fingerprints", columns: [
                .text("wing"), .text("room"), .bitmap("adjectiveOR"), .bitmap("operationalOR"),
                .bitmap("provenanceOR"), .timestamp("updatedAt"),
            ], primaryKey: ["wing", "room"]),
        ]
    )

    /// The schema-19 shape of the tables the v19 → v20 hop modifies: drawers
    /// with the v12 subject trio and the v19 ssc_facts column; kg_facts with the
    /// v13 identity trio but none of the v20 extraction columns. Used to prove
    /// the hop preserves pre-existing rows and stamps the declared defaults on
    /// all twelve new columns.
    static let schema19 = SchemaDeclaration(
        kitID: "LocusKit",
        version: 19,
        tables: [
            TableDeclaration(name: "drawers", columns: [
                .text("id"), .text("content"), .text("parent_node_id"),
                .text("sourceFile", nullable: true), .int("chunkIndex", nullable: true),
                .text("addedBy"), .timestamp("filedAt"), .timestamp("eventTime", nullable: true),
                .text("embeddingModelID"), .timestamp("tombstonedAt", nullable: true),
                .text("removedByBatch", nullable: true),
                .bitmap("provenance"), .bitmap("adjectiveBitmap"), .bitmap("operationalBitmap"),
                ColumnDeclaration(name: "lineageID", type: .text, nullable: false, defaultValue: .text("")),
                ColumnDeclaration(name: "udcCode", type: .text, nullable: false, defaultValue: .text("")),
                .text("udcFacets", nullable: true), .text("wikidataQID", nullable: true),
                .text("wikidataQidsSecondary", nullable: true), .json("ext", nullable: true),
                .text("keyID", nullable: true), .blob("content_hash", nullable: true),
                .blob("content_fingerprint", nullable: true),
                // v12: subject trio added by the v10 → v19 hop.
                .text("subject", nullable: true),
                .text("subject_pipeline_version", nullable: true),
                .timestamp("subject_at", nullable: true),
                // v19: enrichment column added by the v10 → v19 hop.
                .text("ssc_facts", nullable: true),
            ], primaryKey: ["id"],
            // The four drawers projections the v19 DDL created.
            generatedColumns: [
                GeneratedColumn(
                    name: "g_state_cluster",
                    type: .int,
                    expression: .bitAnd(.column("adjectiveBitmap"), .literal(0x3F))
                ),
                GeneratedColumn(
                    name: "g_provenance_source",
                    type: .int,
                    expression: .bitAnd(.column("provenance"), .literal(0xF))
                ),
                GeneratedColumn(
                    name: "g_provenance_confirmation",
                    type: .int,
                    expression: .bitAnd(.shiftRight(.column("provenance"), 4), .literal(0x7))
                ),
                GeneratedColumn(
                    name: "g_operational_channel",
                    type: .int,
                    expression: .bitAnd(.column("operationalBitmap"), .literal(0xF))
                ),
            ]),
            TableDeclaration(name: "kg_facts", columns: [
                .text("id"), .text("subject"), .text("predicate"), .text("object"),
                .text("sourceDrawerID"), .bitmap("adjectiveBitmap"), .bitmap("operationalBitmap"),
                .bitmap("provenanceBitmap"), .timestamp("filedAt"), .json("ext", nullable: true),
                // v13: identity trio added by the v10 → v19 hop.
                ColumnDeclaration(name: "addedBy", type: .text, nullable: false, defaultValue: .text("")),
                ColumnDeclaration(name: "foreignSourceKey", type: .text, nullable: false, defaultValue: .text("")),
                ColumnDeclaration(name: "foreignRecordID", type: .text, nullable: false, defaultValue: .text("")),
            ], primaryKey: ["id"],
            // The kg_facts state projection the v19 DDL created.
            generatedColumns: [
                GeneratedColumn(
                    name: "g_state_cluster",
                    type: .int,
                    expression: .bitAnd(.column("adjectiveBitmap"), .literal(0x3F))
                ),
            ]),
        ]
    )
}
