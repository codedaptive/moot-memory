// BundleStoreTests fixtures shared by the split files of the suite declared in BundleStoreTests.swift.

import CorpusKitTestSupport
import Testing
import Foundation
import SubstrateTypes
import CorpusKit
import PersistenceKit
import PersistenceKitInMemory
@testable import PersistenceKitSQLite
import SQLite3

extension BundleStoreTests {
    func makeStore() async throws -> BundleStore {
        let storage = try makeScratchStorage()
        try await storage.open(schema: BundleStore.schemaDeclaration)
        try await storage.migrate(to: CorpusErasureStore.schemaDeclaration)
        return BundleStore(storage: storage)
    }

    /// The instant every fixture insert is given. `created_at` takes it, and no stamp
    /// in these tests depends on it.
    static let storeRowsNow = Date(timeIntervalSince1970: 1_700_000_000)

    func expectLegacyRefusals(_ storage: any Storage, version: Int) async {
        do {
            try await storage.migrate(to: BundleStore.schemaDeclaration)
            Issue.record("BundleStore migration accepted stored version \(version)")
        } catch StorageError.migrationFailed(let actual, _) {
            #expect(actual == version)
        } catch {
            Issue.record("BundleStore migration returned unexpected error: \(error)")
        }
        do {
            _ = try await Corpus(storage: storage, models: [.deterministic])
            Issue.record("Corpus opened stored version \(version)")
        } catch StorageError.migrationFailed(let actual, _) {
            #expect(actual == version)
        } catch {
            Issue.record("Corpus returned unexpected error: \(error)")
        }
    }

    func expectLegacyColumnsAbsent(_ storage: any Storage) async {
        for column in ["physical_time", "logical_count", "node_id"] {
            await #expect(throws: (any Error).self) {
                try await storage.rowStore.query(
                    table: "chunks", where: nil, orderBy: [], limit: nil, offset: nil, columns: [column])
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────
    // DO NOT REIMPLEMENT SUBSTRATE MATH.
    //
    // SimHash, Hamming, OR-reduce, HammingNN top-K, HLC, AuditGate, NMF, FFT
    // and every other substrate primitive live in SubstrateTypes,
    // SubstrateKernel and SubstrateML. Swift and Rust implementations are
    // byte-identical, gated by conformance vectors
    // (docs/engineering/HARNESS_REFERENCE.md).
    // ─────────────────────────────────────────────────────────────────
    struct BundleStoreSnapshot: Equatable {
        let version: Int
        let schema: [[String]]
        let rows: [String: [[String: TypedValue]]]
    }

    struct SchemaProbeError: Error {
        let message: String
    }

    // SQLite's catalogue is not exposed by PersistenceKit; this read-only probe
    // captures table column declarations and every index definition, including its key.
    func bundleSchemaSnapshot(_ storage: SQLiteStorage) throws -> [[String]] {
        guard case let .sqlite(url, _) = storage.configuration.backend else {
            throw SchemaProbeError(message: "Expected SQLite storage")
        }
        var db: OpaquePointer?
        let result = try SQLiteOpen.sqliteOpenV2(url.path, &db, SQLITE_OPEN_READONLY, nil)
        defer { sqlite3_close(db) }
        guard result == SQLITE_OK, let db else {
            throw SchemaProbeError(message: "Cannot open schema probe: \(result)")
        }
        let sql = """
            SELECT type, name, tbl_name, coalesce(sql, '') FROM sqlite_master
            WHERE type IN ('table', 'index')
              AND tbl_name IN ('chunks', 'corpus_metadata', 'removed_sources')
            ORDER BY type, name
            """
        var statement: OpaquePointer?
        guard sqlite3_prepare_v2(db, sql, -1, &statement, nil) == SQLITE_OK else {
            throw SchemaProbeError(message: String(cString: sqlite3_errmsg(db)))
        }
        defer { sqlite3_finalize(statement) }
        var rows: [[String]] = []
        var status = sqlite3_step(statement)
        while status == SQLITE_ROW {
            rows.append((0..<4).map { column in
                sqlite3_column_text(statement, Int32(column)).map { String(cString: $0) } ?? ""
            })
            status = sqlite3_step(statement)
        }
        guard status == SQLITE_DONE else {
            throw SchemaProbeError(message: String(cString: sqlite3_errmsg(db)))
        }
        return rows
    }

    func bundleStoreSnapshot(_ storage: SQLiteStorage) async throws -> BundleStoreSnapshot {
        var rows: [String: [[String: TypedValue]]] = [:]
        for table in ["chunks", "corpus_metadata", "removed_sources"] {
            guard try await storage.tableExists(table) else { continue }
            let key = table == "chunks" ? "id" : "source_id"
            rows[table] = try await storage.rowStore.query(
                table: table, where: nil,
                orderBy: [OrderClause(column: Column(table: table, name: key), direction: .ascending)],
                limit: nil, offset: nil).map(\.values)
        }
        return try await BundleStoreSnapshot(
            version: storage.currentSchemaVersion(for: "CorpusKit"),
            schema: bundleSchemaSnapshot(storage), rows: rows)
    }

    /// `makeStore`'s steps on an InMemory estate, for the tests that write many rows
    /// and read no stored form.
    func makeInMemoryStore() async throws -> BundleStore {
        let storage = InMemoryStorage(configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
        try await storage.open(schema: BundleStore.schemaDeclaration)
        try await storage.migrate(to: CorpusErasureStore.schemaDeclaration)
        return BundleStore(storage: storage)
    }

    func makeChunk(_ text: String) -> Chunk {
        Chunk(
            sourceID: "doc-A",
            startOffset: 0,
            length: text.count,
            text: text,
            hlc: HLC(physicalTime: 100, logicalCount: 0, nodeID: 1)
        )
    }
}
