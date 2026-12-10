// CorpusCountsMigrationConvergenceTests fixtures shared by the split files of the suite declared in CorpusCountsMigrationConvergenceTests.swift.

import Testing
import Foundation
@testable import CorpusKit
import PersistenceKit
import PersistenceKitSQLite
import PersistenceKitInMemory
import QueueKit
import SubstrateTypes
import CorpusKitTestSupport

extension CorpusCountsMigrationConvergenceTests {
    // MARK: - Schema helpers
    /// The v3 CorpusKitCounts schema: three tables (counts, references, vocab).
    /// Matches the state an estate was in BEFORE the CORPUS-COUNTS-01 migration.
    static func v3Schema() -> SchemaDeclaration {
        SchemaDeclaration(
            kitID: "CorpusKitCounts",
            version: 3,
            tables: [
                TableDeclaration(
                    name: "corpus_provider_counts",
                    columns: [
                        .text("model_id", nullable: false),
                        .text("model_version", nullable: false),
                        .blob("counts", nullable: false),
                        .int("doc_count", nullable: false),
                        .int("vocab_size", nullable: false),
                        .timestamp("updated_at", nullable: false),
                        .json("ext", nullable: true)
                    ],
                    primaryKey: ["model_id", "model_version"]
                ),
                TableDeclaration(
                    name: "corpus_provider_count_references",
                    columns: [
                        .text("model_id", nullable: false),
                        .text("model_version", nullable: false),
                        .text("content_id", nullable: false),
                        .int("revision", nullable: false),
                        .text("digest", nullable: false),
                        .timestamp("updated_at", nullable: false),
                        .json("ext", nullable: true)
                    ],
                    primaryKey: ["model_id", "model_version", "content_id"]
                ),
                TableDeclaration(
                    name: "corpus_provider_vocab",
                    columns: [
                        .text("model_id", nullable: false),
                        .text("model_version", nullable: false),
                        .text("term", nullable: false),
                        .blob("vector", nullable: false),
                        .json("ext", nullable: true)
                    ],
                    primaryKey: ["model_id", "model_version", "term"]
                )
            ],
            indices: [],
            migrations: []
        )
    }

    /// Open a fresh on-disk SQLite storage file. SQLite is required for migration
    /// tests: InMemoryStorage cannot run schema migrations (it always starts
    /// fresh) and would silently hide decode regressions (it returns semantic
    /// TypedValues rather than primitive .text/.int on read, masking real
    /// round-trip bugs — same rationale as CorpusKitTestSupport/makeScratchStorage.swift).
    static func sqliteScratch() throws -> any Storage {
        let url = TestScratch.directory
            .appendingPathComponent("corpuskit-convergence-\(UUID().uuidString).sqlite3")
        return try SQLiteStorage(configuration: EstateConfiguration(
            estateID: UUID(),
            backend: .sqlite(url: url, busyTimeout: 5.0)))
    }

    /// One term's payload (8192 bytes = 2048 f32): deterministic, not all-zero.
    static func termVector(seed: UInt8) -> Data {
        Data((0..<8192).map { UInt8(($0 + Int(seed)) % 251) })
    }

    /// Open a fresh in-memory QueueKit for the latch call. In-memory is acceptable
    /// for the latch in migration tests — we verify job presence, not crash recovery.
    func inMemoryQueue() async throws -> QueueKit {
        let st = InMemoryStorage(configuration: EstateConfiguration(
            estateID: UUID(), backend: .inMemory))
        try await PersistenceKitBackend.openSchema(on: st)
        let backend = PersistenceKitBackend(storage: st)
        return QueueKit(backend: backend)
    }
}
