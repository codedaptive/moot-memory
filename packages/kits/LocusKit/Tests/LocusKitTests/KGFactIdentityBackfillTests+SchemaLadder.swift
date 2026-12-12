// KGFactIdentityBackfillTests+SchemaLadder.swift
// KGFactIdentityBackfillTests: leg 1, the schema ladder adds the identity columns to a schema-10 estate.

import Foundation
import Testing
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

extension KGFactIdentityBackfillTests {
    // MARK: - Leg 1: the schema ladder adds the identity columns

    @Test("a schema-10 estate gains the identity columns and its rows migrate")
    func v12EstateGainsColumnsAndMigrates() async throws {
        let url = makeTempURL()

        // Build the schema-10 estate (no identity columns) with a host-identity
        // fact in the legacy `sourceDrawerID` form.
        let v12Storage = TestStorage.sqlite(url)
        try await v12Storage.open(schema: v10Schema())
        _ = try await v12Storage.rowStore.insert(
            table: "kg_facts",
            values: preKHRowValues(
                id: "f-host", subject: "fleet", predicate: "works_with",
                object: "skippy", sourceDrawerID: "mootx01"))
        await v12Storage.close()

        // The backfill opens through the substrate path; the 10 → 19 ladder
        // entry must add the columns BEFORE the row moves. Without the
        // migration this run dies with "no such column: addedBy".
        let storage = TestStorage.sqlite(url)
        let report = try await KGFactIdentityBackfill.run(
            storage: storage, resolveForeignKey: Self.nullResolver, now: TestInstant.now)

        #expect(report.scanned == 1)
        #expect(report.hostIdentities == 1)
        #expect(report.unclassified == 0)

        let store = try await DrawerStore(storage: storage, now: TestInstant.now)
        let fact = try #require(try await store.getKGFact(id: "f-host"))
        #expect(fact.addedBy == "mootx01")
        #expect(fact.sourceDrawerID.isEmpty,
            "host identity must leave sourceDrawerID after the move")
        await storage.close()
    }

    /// The schema at the supported upgrade floor (schema 10): identical to the
    /// live declaration except `kg_facts` lacks the identity trio, and the ladder
    /// is empty so opening records exactly version 10, as a CE 1.0.x estate on
    /// disk is recorded. The 10 → 19 step adds the missing columns.
    private func v10Schema() -> SchemaDeclaration {
        let live = LocusKitSchema.schema
        let postV10KGFactColumns: Set<String> = [
            "addedBy", "foreignSourceKey", "foreignRecordID", "evidenceQuote",
            "evidenceStart", "evidenceEnd", "evidenceStartUTF8Byte",
            "evidenceEndUTF8Byte", "sourceDigest", "extractorProviderID",
            "extractorModelID", "extractorModelVersion", "extractionSchemaVersion",
            "searchProjection", "searchProjectionVersion",
        ]
        let v10KGFacts = TableDeclaration(
            name: "kg_facts",
            columns: LocusKitSchema.kgFactsTable.columns.filter {
                !postV10KGFactColumns.contains($0.name)
            },
            primaryKey: LocusKitSchema.kgFactsTable.primaryKey,
            generatedColumns: LocusKitSchema.kgFactsTable.generatedColumns
        )
        return SchemaDeclaration(
            kitID: LocusKitSchema.kitID,
            version: LocusKitSchema.supportedUpgradeFloor,
            tables: live.tables.compactMap {
                if $0.name == "fact_extractor_models" { return nil }
                return $0.name == "kg_facts" ? v10KGFacts : $0
            },
            indices: live.indices,
            migrations: []
        )
    }

    /// Raw kg_facts row: exactly the columns the schema-10 table has.
    private func preKHRowValues(
        id: String, subject: String, predicate: String, object: String,
        sourceDrawerID: String
    ) -> [String: TypedValue] {
        [
            "id": .text(id),
            "subject": .text(subject),
            "predicate": .text(predicate),
            "object": .text(object),
            "sourceDrawerID": .text(sourceDrawerID),
            "adjectiveBitmap": .bitmap(0),
            "operationalBitmap": .bitmap(0),
            "provenanceBitmap": .bitmap(0),
            "filedAt": .timestamp(t(1_700_000_000)),
        ]
    }
}
