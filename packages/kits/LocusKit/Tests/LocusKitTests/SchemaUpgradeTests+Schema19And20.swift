// SchemaUpgradeTests+Schema19And20.swift
//
// The schema-19 and schema-20 hops of SchemaUpgradeTests: data kept, extraction defaults applied,
// and the event time repaired.

import Testing
import Foundation
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

extension SchemaUpgradeTests {

    @Test("a populated schema-19 estate lands at the current version preserving data, applying extraction schema defaults and repairing the event time")
    func schema19LandsAtCurrent() async throws {
        let url = TestStorage.tempURL()
        let drawerID = "d-v19-1"
        let factID   = "f-v19-1"

        // 1. Stamp the database at schema 19 and insert one row in each table
        //    using only the v19 columns — the twelve v20 extraction columns do
        //    not exist yet in this fixture.
        do {
            let stamp = TestStorage.sqlite(url)
            try await stamp.open(schema: Self.schema19)
            #expect(try await stamp.currentSchemaVersion(for: "LocusKit") == 19)
            _ = try await stamp.rowStore.insert(table: "drawers", values: [
                "id": .text(drawerID), "content": .text("v19 drawer"),
                "parent_node_id": .text("n1"), "addedBy": .text("test"),
                "filedAt": .text("2024-01-01T00:00:00Z"), "embeddingModelID": .text("t1"),
                "provenance": .int(0), "adjectiveBitmap": .int(0), "operationalBitmap": .int(0),
                "lineageID": .text(""), "udcCode": .text(""),
            ])
            _ = try await stamp.rowStore.insert(table: "kg_facts", values: [
                "id": .text(factID), "subject": .text("sky"), "predicate": .text("is"),
                "object": .text("blue"), "sourceDrawerID": .text(drawerID),
                "adjectiveBitmap": .int(0), "operationalBitmap": .int(0),
                "provenanceBitmap": .int(0), "filedAt": .text("2024-01-01T00:00:00Z"),
                "addedBy": .text(""), "foreignSourceKey": .text(""), "foreignRecordID": .text(""),
            ])
            // Confirm both rows landed before the hop.
            #expect(try await stamp.rowStore.count(table: "drawers", where: nil) == 1)
            #expect(try await stamp.rowStore.count(table: "kg_facts", where: nil) == 1)
            await stamp.close()
        }
        // 2. Confirm the upgrade path routes v19 to a hop — the same decision the
        //    upgrade command makes before opening the schema.
        #expect(LocusKitSchema.upgradePath(storedVersion: 19) == .upgrade(from: 19))

        // 3. Reopen through the full schema: applies the v19 → v20 hop and every later hop.
        let storage = TestStorage.sqlite(url)
        try await storage.open(schema: LocusKitSchema.schema)

        // a. Schema version is the current version after the hops.
        #expect(try await storage.currentSchemaVersion(for: "LocusKit") == LocusKitSchema.version)
        #expect(LocusKitSchema.version == 25)

        // b. Both pre-existing rows survived the hop unchanged in count.
        #expect(try await storage.rowStore.count(table: "drawers", where: nil) == 1)
        #expect(try await storage.rowStore.count(table: "kg_facts", where: nil) == 1)

        // c. All twelve new kg_facts extraction columns carry their declared
        //    defaults on the pre-existing row.
        let factRows = try await storage.rowStore.query(
            table: "kg_facts", where: nil, orderBy: [], limit: nil, offset: nil)
        let row = try #require(factRows.first)
        // The primary key survives the hop unchanged.
        #expect(row["id"] == .some(.text(factID)))
        // Text columns: declared DEFAULT ''.
        #expect(row["evidenceQuote"] == .some(.text("")))
        #expect(row["sourceDigest"] == .some(.text("")))
        #expect(row["extractorProviderID"] == .some(.text("")))
        #expect(row["extractorModelID"] == .some(.text("")))
        #expect(row["extractorModelVersion"] == .some(.text("")))
        #expect(row["extractionSchemaVersion"] == .some(.text("")))
        #expect(row["searchProjection"] == .some(.text("")))
        #expect(row["searchProjectionVersion"] == .some(.text("")))
        // Int columns: declared DEFAULT -1.
        #expect(row["evidenceStart"] == .some(.int(-1)))
        #expect(row["evidenceEnd"] == .some(.int(-1)))
        #expect(row["evidenceStartUTF8Byte"] == .some(.int(-1)))
        #expect(row["evidenceEndUTF8Byte"] == .some(.int(-1)))

        // d. fact_extractor_models exists and holds zero rows. The runner creates
        //    it on any open, so this documents the table rather than testing the hop.
        #expect(await columnsExist(storage, table: "fact_extractor_models", columns: ["recipe_id", "is_active"]))
        #expect(try await storage.rowStore.count(table: "fact_extractor_models", where: nil) == 0)

        // e. A value written at v19 into an existing column reads back unchanged.
        #expect(row["predicate"] == .some(.text("is")))
        // f. The v22 → v23 hop repaired the drawer's missing event time with its
        //    creation time and the column now refuses NULL.
        let drawerRows = try await storage.rowStore.query(
            table: "drawers", where: nil, orderBy: [], limit: nil, offset: nil)
        let drawerRow = try #require(drawerRows.first)
        #expect(drawerRow["eventTime"] == drawerRow["filedAt"], "\(drawerRow)")
        await #expect(throws: (any Error).self) {
            _ = try await storage.rowStore.insert(table: "drawers", values: [
                "id": .text("d-null-event-time"), "content": .text("refused"),
                "parent_node_id": .text("n1"), "addedBy": .text("test"),
                "filedAt": .text("2024-01-01T00:00:00Z"), "embeddingModelID": .text("t1"),
                "provenance": .int(0), "adjectiveBitmap": .int(0), "operationalBitmap": .int(0),
                "lineageID": .text(""), "udcCode": .text(""),
            ])
        }
        await storage.close()
    }

    @Test("a schema-20 estate with a dated row and an undated row lands at the current version: the undated row takes its creation time, the dated row is untouched")
    func schema20LandsAtCurrentRepairingEventTime() async throws {
        let url = TestStorage.tempURL()
        // The v20 layout as far as the v22 → v23 hop reads it: the drawers table
        // with a nullable eventTime, stamped 20 in the ledger.
        let schema20 = SchemaDeclaration(kitID: "LocusKit", version: 20, tables: Self.schema19.tables)
        do {
            let stamp = TestStorage.sqlite(url)
            try await stamp.open(schema: schema20)
            #expect(try await stamp.currentSchemaVersion(for: "LocusKit") == 20)
            for (id, eventTime) in [("d-dated", "2020-05-05T05:05:05Z"), ("d-undated", nil)] {
                var values: [String: TypedValue] = [
                    "id": .text(id), "content": .text("v20 drawer"),
                    "parent_node_id": .text("n1"), "addedBy": .text("test"),
                    "filedAt": .text("2024-01-01T00:00:00Z"), "embeddingModelID": .text("t1"),
                    "provenance": .int(0), "adjectiveBitmap": .int(0), "operationalBitmap": .int(0),
                    "lineageID": .text(""), "udcCode": .text(""),
                ]
                if let eventTime { values["eventTime"] = .text(eventTime) }
                _ = try await stamp.rowStore.insert(table: "drawers", values: values)
            }
            await stamp.close()
        }
        #expect(LocusKitSchema.upgradePath(storedVersion: 20) == .upgrade(from: 20))
        let storage = TestStorage.sqlite(url)
        try await storage.open(schema: LocusKitSchema.schema)
        #expect(try await storage.currentSchemaVersion(for: "LocusKit") == 25)
        let rows = try await storage.rowStore.query(table: "drawers", where: nil, orderBy: [], limit: nil, offset: nil)
        #expect(rows.count == 2)
        let dated = try #require(rows.first { $0["id"] == .text("d-dated") })
        let undated = try #require(rows.first { $0["id"] == .text("d-undated") })
        #expect(dated["eventTime"] == .text("2020-05-05T05:05:05Z") || dated["eventTime"] == .timestamp(Date(timeIntervalSince1970: 1_588_655_105)), "\(dated)")
        #expect(undated["eventTime"] == undated["filedAt"], "\(undated)")
        // The upgraded file serves a DrawerStore read of both rows.
        let store = try await DrawerStore(storage: storage, now: TestInstant.now)
        let loaded = try #require(try await store.getDrawer(id: "d-undated"))
        #expect(loaded.eventTime == loaded.filedAt)
        await storage.close()
    }
}
