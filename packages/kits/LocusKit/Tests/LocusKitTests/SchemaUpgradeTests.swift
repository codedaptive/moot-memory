// SchemaUpgradeTests.swift
//
// The v10 → v19 → v20 → v21 → v22 → v23 → v24 → v25 ladder against a
// schema-10 SQLite file.
//
// The fixture is built in SchemaUpgradeTests+Fixtures.swift from the CE v1.0.37 declaration shape (schema
// 10: no subject trio, no kg_facts identity trio, no operationalAND, none
// of the v16–v18 objects), stamped 10 in the ledger by opening it with a
// version-10 declaration. Opening it again with the current LocusKit
// schema must land at the current version with the encoder and fact-extractor registries,
// surviving v11–v15 deltas present, and none of the retired objects.
//
// Failure modes pinned:
//   1. The ladder silently re-appearing: a `distilled` column or an
//      `adornments` table after the hop.
//   2. A missing surviving delta: `subject`, `addedBy`, `operationalAND`.
//   3. The refusal gate: `upgradePath` for 18 and 11 is `.unsupported`,
//      pinned by `SchemaUpgradeGateTests` (the value-only suite in
//      `SchemaUpgradeGateTests.swift`), which also pins the schema-25 hop
//      declaration.

import Testing
import Foundation
import PersistenceKit
import PersistenceKitSQLite
@testable import LocusKit

@Suite("Schema upgrade v10 → current", .scratchDirectory)
struct SchemaUpgradeTests {

    /// True when every column exists on `table`. Probed with an UPDATE whose
    /// predicate never matches. The SET targets are column names, not
    /// expressions, so SQLite resolves each one against the table when the
    /// statement is prepared: an unknown column fails with "no such column"
    /// and a missing table with "no such table", whether or not any row
    /// matches. The probe reads no value, so it does not depend on how a
    /// SELECT treats an unresolved name; PersistenceKit turns that fallback
    /// off (B-31).
    func columnsExist(_ storage: any Storage, table: String, columns: [String]) async -> Bool {
        do {
            var values: [String: TypedValue] = [:]
            for column in columns { values[column] = .null }
            _ = try await storage.rowStore.update(table: table, values: values, where: .isFalse)
            return true
        } catch {
            return false
        }
    }

    @Test("a schema-10 estate lands at the current version with only the surviving deltas")
    func schema10LandsAtCurrent() async throws {
        let url = TestStorage.tempURL()
        do {
            let stamp = TestStorage.sqlite(url)
            try await stamp.open(schema: Self.schema10)
            #expect(try await stamp.currentSchemaVersion(for: "LocusKit") == 10)
            await stamp.close()
        }
        let storage = TestStorage.sqlite(url)
        try await storage.open(schema: LocusKitSchema.schema)
        #expect(try await storage.currentSchemaVersion(for: "LocusKit") == LocusKitSchema.version)
        #expect(LocusKitSchema.version == 25)

        // v19 additions.
        #expect(await columnsExist(storage, table: "encoder_models", columns: ["model_id", "is_active"]))
        #expect(await columnsExist(storage, table: "drawers", columns: ["ssc_facts"]))
        #expect(await columnsExist(storage, table: "fact_extractor_models", columns: ["recipe_id", "is_active"]))
        #expect(await columnsExist(storage, table: "kg_facts", columns: [
            "evidenceQuote", "evidenceStart", "evidenceEnd", "sourceDigest",
            "extractorProviderID", "extractorModelID", "searchProjection",
            "searchProjectionVersion",
        ]))
        // Surviving v11–v15 deltas.
        #expect(await columnsExist(storage, table: "drawers", columns: ["subject", "subject_pipeline_version", "subject_at"]))
        #expect(await columnsExist(storage, table: "kg_facts", columns: ["addedBy", "foreignSourceKey", "foreignRecordID"]))
        #expect(await columnsExist(storage, table: "container_fingerprints", columns: ["operationalAND"]))
        #expect(await columnsExist(storage, table: "recall_trace", columns: ["door", "composition", "laneRanks"]))
        // Retired objects never created.
        #expect(!(await columnsExist(storage, table: "drawers", columns: ["distilled"])), "distilled must not appear")
        #expect(!(await columnsExist(storage, table: "drawers", columns: ["distilled_source_digest"])))
        #expect(!(await columnsExist(storage, table: "drawers", columns: ["adornment"])))
        // Table absence is read from the catalog, errors propagating, so a
        // refused or failed read cannot pass for "absent". The `drawers`
        // check proves the probe reports a table the schema does create.
        #expect(try await storage.tableExists("drawers"), "drawers must exist")
        #expect(try await storage.tableExists("adornments") == false, "adornments must not appear")
        #expect(try await storage.tableExists("adornment_minters") == false, "adornment_minters must not appear")

        // The upgraded file serves a DrawerStore round trip.
        let store = try await DrawerStore(storage: storage, now: TestInstant.now)
        let id = TestStorage.tid("after-upgrade")
        try await store.addDrawer(Drawer(id: id, content: "post-upgrade row",
                                         parentNodeId: TestStorage.tid("room-upgrade"),
                                         addedBy: "bilby", filedAt: Date(timeIntervalSince1970: 1_700_000_000),
                                         embeddingModelID: "test-v1", udcCode: "001"), now: TestInstant.now)
        let loaded = try #require(try await store.getDrawer(id: id))
        #expect(loaded.sscFacts == nil && !loaded.isSpanIndexed && !loaded.areFactsExtracted)
        await storage.close()
    }
}
