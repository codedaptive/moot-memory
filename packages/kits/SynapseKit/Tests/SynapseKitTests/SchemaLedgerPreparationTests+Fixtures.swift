// SchemaLedgerPreparationTests+Fixtures.swift
//
// The ledger, version and storage helpers of SchemaLedgerPreparationTests
// (SchemaLedgerPreparationTests.swift), and the SQLite estate run of its test 5.

import Foundation
import PersistenceKit
import PersistenceKitInMemory
import PersistenceKitSQLite
import Testing
@testable import SynapseKit

private let testNow = Date(timeIntervalSince1970: 1_756_000_000)

/// Record a schema-version ledger row for `kitID` at `version` without
/// declaring any table: the row a store leaves behind when it opens an estate.
func seedLedger(_ storage: any Storage, kitID: String, version: Int) async throws {
    try await storage.migrate(to: SchemaDeclaration(kitID: kitID, version: version, tables: []))
}

func version(_ storage: any Storage, _ kitID: String) async throws -> Int {
    try await storage.currentSchemaVersion(for: kitID)
}

func inMemory() -> InMemoryStorage {
    InMemoryStorage(configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
}

extension SchemaLedgerPreparationTests {
    /// Build a SQLite estate a pre-rename runtime left behind: the vector
    /// tables at their current layout under the OLD ledger id, one `vectors`
    /// row at generation 3. With `seedCurrentIDRow` a ledger row under the
    /// NEW id at the current version is added as well (the conflicted
    /// ledger). Then (optionally) prepare the ledger, apply the current
    /// declaration, and report the row count, that row's generation, and the
    /// ledger versions under the NEW and the OLD id.
    func sqliteVectorStateAfterMigrate(
        prepareFirst: Bool, seedCurrentIDRow: Bool = false
    ) async throws -> (rows: Int, generation: Int64, newVersion: Int, oldVersion: Int) {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("synapsekit-ledger-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let storage = try SQLiteStorage(configuration: EstateConfiguration(
            estateID: UUID(),
            backend: .sqlite(url: dir.appendingPathComponent("estate.sqlite"), busyTimeout: 5.0)))

        let current = VectorStore.schemaDeclaration
        let legacy = SchemaDeclaration(
            kitID: VectorStore.formerKitIDs[0],
            version: current.version,
            tables: current.tables,
            indices: current.indices,
            migrations: current.migrations)
        try await storage.migrate(to: legacy)
        _ = try await storage.rowStore.insert(table: "vectors", values: [
            "id": .uuid(UUID()),
            "item_id": .text("item-1"),
            "vector_index": .int(0),
            "model_id": .text("model-1"),
            "model_version": .text("1"),
            "kind": .int(0),
            "dim": .int(256),
            "payload": .blob(Data(repeating: 0xA5, count: 32)),
            "scale": .null,
            "filed_at": .timestamp(testNow),
            "ext": .null,
            "generation": .int(3),
        ])

        if seedCurrentIDRow {
            try await seedLedger(storage, kitID: VectorStore.kitID, version: current.version)
        }
        if prepareFirst {
            try await VectorStore.prepareSchemaLedger(storage: storage)
        }
        try await storage.migrate(to: current)
        let vectors = try await storage.rowStore.query(table: "vectors")
        var generation: Int64 = -1
        if case let .int(value)? = vectors.first?["generation"] { generation = value }
        let newVersion = try await version(storage, VectorStore.kitID)
        let oldVersion = try await version(storage, VectorStore.formerKitIDs[0])
        await storage.close()
        return (vectors.count, generation, newVersion, oldVersion)
    }
}
