// SharedRowsRetainedIndexTests.swift
//
// The partial index behind the release sweep:
// `idx_corpus_index_state_shared_rows_retained` on `corpus_index_state(content_id)`,
// declared `WHERE (operational_bitmap & 65537) = 65537`.
//
// Why it exists. A removal that left vector rows in a representation family another
// consumer still claims sets bit 16 (`indexBitSharedRowsRetained`) on the tombstone,
// and the release sweep (`sharedRowsRetainedContentIDs()`) reads every such tombstone
// once per reconcile. With no index that read scans the whole `corpus_index_state`
// table. The partial index holds only the rows whose bits match, so the sweep's cost
// follows the number of tombstones it returns. The mask 65537 is bit 0
// (`indexBitRemoved`) | bit 16 (`indexBitSharedRowsRetained`): both bits must be set,
// which is exactly what the sweep asks for.
//
// The index is only usable when the query's predicate is the index's own term. The
// sweep's predicate must therefore be one `bitmaskAll` over the 65537 mask, not two
// terms ANDed together: SQLite plans a partial index against each WHERE term on its
// own. T4 and T6 pin the single-term shape at the SQL level. Nothing in this file reads
// the sweep's own query text; T7 ties the index to the predicate value the sweep
// reads, so the two cannot drift apart.
//
// This file holds the cases that run on SQLite estate files. T1 and T7, which read
// only the declaration, are in Tests/CorpusKitTests/SharedRowsRetainedIndexTests.swift.
//
// Failure modes pinned:
//   1. A fresh estate receives the index, and its catalogue DDL carries the predicate
//      with the mask as a literal (T2).
//   2. A populated estate at the current kit version receives the index on the next
//      migrate. The version stays 4 and no row changes: the index is created by
//      `CREATE INDEX IF NOT EXISTS` on every migrate, not by a version step (T3).
//   3. On SQLite the sweep's single-term predicate plans through the index with the
//      mask bound to 65537, and does not plan through it with the mask bound to 1 (T4).
//   4. The sweep returns exactly the removed tombstones with bit 16, in id order (T5).
//      It passes before the index exists too: a regression pin for the predicate
//      rewrite, not a test of the index.
//   5. The predicate the sweep runs, compiled by the SQLite compiler exactly as a query
//      compiles it, plans through the index with its bound mask (T6).
//   6. A version-1 estate, which has no `operational_bitmap` column, opens with the
//      real declaration. The declared index is created after the ladder adds the
//      column, so the open reaches version 4 without a column error. It keeps every
//      row, and a row marked after the ladder is indexed: the sweep reads it and
//      `integrity_check` is ok (T8).

import Foundation
import PersistenceKit
@testable import PersistenceKitSQLite
import SQLite3
import Testing

@testable import CorpusKit
import CorpusKitTestSupport

@Suite("Shared-rows-retained partial index", .scratchDirectory)
struct SharedRowsRetainedIndexTests {

    @Test("T2: a fresh estate gets the index, with the predicate in its catalogue DDL")
    func freshEstateGetsIndex() async throws {
        let url = TestScratch.directory
            .appendingPathComponent("shared-rows-fresh-\(UUID().uuidString).sqlite3")
        try await migrateEstate(url, to: CorpusIndexStateStore.schemaDeclaration)

        let rows = try indexCatalogueRows(url, named: Self.sharedRowsIndexName)
        let row = try #require(rows.first, "no index named \(Self.sharedRowsIndexName) in sqlite_master")
        #expect(rows.count == 1, "index catalogue rows: \(rows)")
        #expect(row.type == "index")
        #expect(row.tableName == "corpus_index_state")
        #expect(row.sql?.contains("WHERE (\"operational_bitmap\" & 65537) = 65537") == true,
                "catalogue DDL: \(row.sql ?? "nil")")
    }

    @Test("T3: a populated estate gets the index on reopen, with every row and the version unchanged")
    func populatedEstateReceivesIndexOnReopen() async throws {
        let (url, rows) = try await preChangeEstate()

        let storage = try openEstate(url)
        try await storage.migrate(to: CorpusIndexStateStore.schemaDeclaration)
        let store = CorpusIndexStateStore(storage: storage)
        for row in rows {
            let reread = try #require(try await store.state(for: row.contentID),
                                      "row \(row.contentID) vanished on reopen")
            #expect(reread.contentID == row.contentID)
            #expect(reread.operationalBitmap == row.operationalBitmap,
                    "operational_bitmap of \(row.contentID)")
            #expect(reread.updatedAt == row.updatedAt, "updated_at of \(row.contentID)")
        }
        // The index is created on every migrate, so the stored version does not move.
        #expect(try await storage.currentSchemaVersion(for: "CorpusKitIndexState") == 4)
        await storage.close()

        let indexRows = try indexCatalogueRows(url, named: Self.sharedRowsIndexName)
        #expect(indexRows.count == 1, "index catalogue rows after reopen: \(indexRows)")
    }

    @Test("T4: on SQLite the sweep's predicate plans through the index at mask 65537, not at mask 1")
    func sweepPredicatePlansThroughIndex() async throws {
        let (url, _) = try await preChangeEstate()
        try await migrateEstate(url, to: CorpusIndexStateStore.schemaDeclaration)

        let planAtMask = try sharedRowsPlan(url, bindings: [65537, 65537])
        #expect(planAtMask.contains { $0.contains(Self.sharedRowsIndexName) },
                "plan with mask 65537: \(planAtMask)")

        // Positive control: the same statement with a mask the index does not match
        // must not name the index, or the check above proves nothing.
        let control = try sharedRowsPlan(url, bindings: [1, 1])
        #expect(!control.contains { $0.contains(Self.sharedRowsIndexName) },
                "control plan with mask 1: \(control)")
    }

    @Test("T5: the sweep returns exactly the removed tombstones with bit 16, in id order")
    func sweepReturnsSharedRowsTombstones() async throws {
        let (url, _) = try await preChangeEstate()
        let storage = try openEstate(url)
        try await storage.migrate(to: CorpusIndexStateStore.schemaDeclaration)
        let ids = try await CorpusIndexStateStore(storage: storage).sharedRowsRetainedContentIDs()
        await storage.close()
        // `a` (no bits) and `b` (removed only) must not appear; `c` and `d` must.
        #expect(ids == ["c", "d"])
    }

    @Test("T6: the sweep's compiled predicate plans through the index at mask 65537")
    func compiledSweepPredicatePlansThroughIndex() async throws {
        let (url, _) = try await preChangeEstate()
        try await migrateEstate(url, to: CorpusIndexStateStore.schemaDeclaration)

        // The compiler's output is the WHERE text a query carries, with the mask as two
        // bound parameters. Probe that exact text rather than a hand-written copy of it.
        let compiled = try SQLitePredicateCompiler.compile(CorpusIndexStateStore.sharedRowsRetainedPredicate)
        let bindings = try compiled.bindings.map { value -> Int64 in
            switch value {
            case .int(let i), .bitmap(let i): return i
            default: throw RawProbeFailure(detail: "unexpected predicate binding \(value)")
            }
        }
        let plan = try queryPlan(
            url,
            sql: "EXPLAIN QUERY PLAN SELECT \"content_id\" FROM \"corpus_index_state\" WHERE " + compiled.sql,
            bindings: bindings)
        #expect(plan.contains { $0.contains(Self.sharedRowsIndexName) },
                "compiled predicate \(compiled.sql) bindings \(bindings), plan: \(plan)")
    }

    @Test("T8: a version-1 estate opens with the index declared, reaches version 4, keeps its rows, and indexes later marks")
    func versionOneEstateOpensAndGainsIndex() async throws {
        let url = TestScratch.directory
            .appendingPathComponent("shared-rows-v1-\(UUID().uuidString).sqlite3")
        let updatedAt = Date(timeIntervalSince1970: 1_700_000_000)

        // Write a v1 estate: the six v1 columns only.
        let v1 = try openEstate(url)
        try await v1.migrate(to: Self.versionOneDeclaration)
        for id in ["a", "b", "c"] {
            _ = try await v1.rowStore.upsert(
                table: "corpus_index_state",
                values: [
                    "content_id": .text(id),
                    "revision": .int(1),
                    "digest": .text("digest-\(id)"),
                    "index_version": .int(2),
                    "applied_cursor": .null,
                    "updated_at": .timestamp(updatedAt),
                ],
                conflictColumns: ["content_id"])
        }
        #expect(try await v1.currentSchemaVersion(for: "CorpusKitIndexState") == 1)
        await v1.close()
        #expect(try indexCatalogueRows(url, named: Self.sharedRowsIndexName).isEmpty,
                "the v1 estate must not carry the index before the reopen")

        // Reopen with the real declaration. The index is created after the ladder adds
        // `operational_bitmap`; a throw here is the open failing on a v1 estate.
        let storage = try openEstate(url)
        try await storage.migrate(to: CorpusIndexStateStore.schemaDeclaration)
        #expect(try await storage.currentSchemaVersion(for: "CorpusKitIndexState") == 4)
        let store = CorpusIndexStateStore(storage: storage)
        for id in ["a", "b", "c"] {
            let row = try #require(try await store.state(for: id), "row \(id) vanished on the v1 open")
            #expect(row.revision == 1)
            #expect(row.digest == "digest-\(id)")
            #expect(row.indexVersion == 2)
            #expect(row.updatedAt == updatedAt, "updated_at of \(id)")
            // The v1 -> v2 step adds the column with its default.
            #expect(row.operationalBitmap == 0, "operational_bitmap of \(id)")
        }

        // A tombstone marked after the ladder ran must enter the index and be swept.
        try await store.softRemove(contentID: "c", now: updatedAt, sharedRowsRetained: true)
        #expect(try await store.sharedRowsRetainedContentIDs() == ["c"])
        await storage.close()

        let indexRows = try indexCatalogueRows(url, named: Self.sharedRowsIndexName)
        #expect(indexRows.count == 1, "index catalogue rows after the v1 open: \(indexRows)")
        let plan = try sharedRowsPlan(url, bindings: [65537, 65537])
        #expect(plan.contains { $0.contains(Self.sharedRowsIndexName) }, "plan with mask 65537: \(plan)")
        // integrity_check compares each index against its table, partial predicate
        // included, so an index that missed the marked row reports here.
        let integrity = try withReadOnlyHandle(url) { db -> [String] in
            var stmt: OpaquePointer?
            guard sqlite3_prepare_v2(db, "PRAGMA integrity_check", -1, &stmt, nil) == SQLITE_OK else {
                throw RawProbeFailure(detail: String(cString: sqlite3_errmsg(db)))
            }
            defer { sqlite3_finalize(stmt) }
            var lines: [String] = []
            while sqlite3_step(stmt) == SQLITE_ROW { lines.append(columnText(stmt, 0) ?? "") }
            return lines
        }
        #expect(integrity == ["ok"], "integrity_check: \(integrity)")
    }
}
