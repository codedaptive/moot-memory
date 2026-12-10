// InvertedIndexStoreTests fixtures: the helpers, fakes and fixtures its test files share.
// Past 150 lines: the setup for InvertedIndexStoreTests's tests; one file keeps the helpers its tests share.

import Testing
import Foundation
import SubstrateTypes
import PersistenceKit
import PersistenceKitSQLite
import PersistenceKitInMemory
@testable import CorpusKit
import CorpusKitProviders
import CorpusKitTestSupport

extension InvertedIndexStoreTests {
    // MARK: - SQLite helpers for InvertedIndexStore tests
    func makeSQLiteStorageForIndex(residency: ResidencyHint = .ramResident) throws -> SQLiteStorage {
        let tmpDir = TestScratch.directory
            .appendingPathComponent("iix-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        let dbURL = tmpDir.appendingPathComponent("iix.sqlite")
        return try SQLiteStorage(configuration: EstateConfiguration(
            estateID: UUID(),
            backend: .sqlite(url: dbURL, busyTimeout: 5.0),
            residencyHint: residency
        ))
    }

    /// The backends the InvertedIndexStore tests run on.
    enum IndexStoreBackend: String, CaseIterable, Sendable, CustomTestStringConvertible {
        case inMemory, sqlite
        var testDescription: String { rawValue }
    }

    /// One `iix_termfreqs` row.
    struct TermFreqRow: Comparable, Sendable, CustomStringConvertible {
        let term: String
        let itemID: String
        let freq: Int64
        init(_ term: String, _ itemID: String, _ freq: Int64) {
            self.term = term; self.itemID = itemID; self.freq = freq
        }
        static func < (a: Self, b: Self) -> Bool {
            (a.term, a.itemID, a.freq) < (b.term, b.itemID, b.freq)
        }
        var description: String { "(\(term),\(itemID),\(freq))" }
    }

    /// One `iix_doclens` row.
    struct DocLenRow: Comparable, Sendable, CustomStringConvertible {
        let itemID: String
        let length: Int64
        init(_ itemID: String, _ length: Int64) {
            self.itemID = itemID; self.length = length
        }
        static func < (a: Self, b: Self) -> Bool {
            (a.itemID, a.length) < (b.itemID, b.length)
        }
        var description: String { "(\(itemID),\(length))" }
    }

    struct MalformedIndexRow: Error {}

    struct IndexRollback: Error {}

    /// A fresh storage on `backend` holding the InvertedIndexStore schema.
    func makeStorage(
        _ backend: IndexStoreBackend, residency: ResidencyHint = .ramResident
    ) async throws -> any Storage {
        let storage: any Storage
        switch backend {
        case .inMemory:
            storage = InMemoryStorage(configuration: EstateConfiguration(
                estateID: UUID(), backend: .inMemory, residencyHint: residency))
        case .sqlite:
            storage = try makeSQLiteStorageForIndex(residency: residency)
        }
        try await storage.open(schema: InvertedIndexStore.schemaDeclaration)
        return storage
    }

    /// A fresh opened store on `backend`.
    func makeStore(
        _ backend: IndexStoreBackend, residency: ResidencyHint = .ramResident
    ) async throws -> (any Storage, InvertedIndexStore) {
        let storage = try await makeStorage(backend, residency: residency)
        let store = InvertedIndexStore(storage: storage)
        try await store.open()
        return (storage, store)
    }

    /// The whole `iix_termfreqs` table as sorted (term, item_id, freq) rows.
    func termFreqRows(_ storage: any Storage) async throws -> [TermFreqRow] {
        try await storage.rowStore.query(table: "iix_termfreqs", where: nil).map { row in
            guard case .text(let term) = row["term"],
                  case .text(let item) = row["item_id"],
                  case .int(let freq) = row["freq"]
            else { throw MalformedIndexRow() }
            return TermFreqRow(term, item, freq)
        }.sorted()
    }

    /// The whole `iix_doclens` table as sorted (item_id, length) rows.
    func docLenRows(_ storage: any Storage) async throws -> [DocLenRow] {
        try await storage.rowStore.query(table: "iix_doclens", where: nil).map { row in
            guard case .text(let item) = row["item_id"],
                  case .int(let length) = row["length"]
            else { throw MalformedIndexRow() }
            return DocLenRow(item, length)
        }.sorted()
    }

    // Shared vectors: the Rust twin in rust/tests/inverted_index_tests/store.rs uses the same.
    static let doc1V1 = ["alpha", "alpha", "beta", "gamma"]

    static let doc2 = ["gamma", "beta"]

    static let doc1V2 = ["alpha", "beta", "beta", "beta", "delta"]

    static let firstIndexTermFreqs = [
        TermFreqRow("alpha", "doc-1", 2), TermFreqRow("beta", "doc-1", 1),
        TermFreqRow("beta", "doc-2", 1), TermFreqRow("gamma", "doc-1", 1),
        TermFreqRow("gamma", "doc-2", 1)
    ]

    static let firstIndexDocLens = [DocLenRow("doc-1", 4), DocLenRow("doc-2", 2)]

    static let reIndexTermFreqs = [
        TermFreqRow("alpha", "doc-1", 1), TermFreqRow("beta", "doc-1", 3),
        TermFreqRow("beta", "doc-2", 1), TermFreqRow("delta", "doc-1", 1),
        TermFreqRow("gamma", "doc-2", 1)
    ]

    static let reIndexDocLens = [DocLenRow("doc-1", 5), DocLenRow("doc-2", 2)]

    /// A store on `backend` whose storage counts `iix_` deletes, holding
    /// doc-1 and doc-2 from the shared vectors.
    func makeCountedStoreWithTwoDocs(
        _ backend: IndexStoreBackend
    ) async throws -> (any Storage, InvertedIndexStore, IIXDeleteCounter) {
        let counter = IIXDeleteCounter()
        let storage = DeleteCountingStorage(inner: try await makeStorage(backend), counter: counter)
        let store = InvertedIndexStore(storage: storage)
        try await store.open()
        try await store.index(itemID: "doc-1", tokens: Self.doc1V1)
        try await store.index(itemID: "doc-2", tokens: Self.doc2)
        #expect(try await termFreqRows(storage) == Self.firstIndexTermFreqs)
        return (storage, store, counter)
    }

    /// Counts `iix_` deletes that arrive through the storage's own row store
    /// (an autocommit, outside any transaction) and the transactions whose row
    /// store received at least one `iix_` delete.
    final class IIXDeleteCounter: @unchecked Sendable {
        private let lock = NSLock()
        private var direct = 0
        private var transactions = 0
        func noteDirect(table: String) {
            guard table.hasPrefix("iix_") else { return }
            lock.lock(); direct += 1; lock.unlock()
        }
        func noteTransaction() { lock.lock(); transactions += 1; lock.unlock() }
        /// `iix_` deletes through the storage-level row store.
        var directDeletes: Int { lock.lock(); defer { lock.unlock() }; return direct }
        /// Transactions that deleted `iix_` rows.
        var iixDeleteTransactions: Int { lock.lock(); defer { lock.unlock() }; return transactions }
    }

    /// Marks that one transaction's row store received an `iix_` delete.
    final class IIXDeleteFlag: @unchecked Sendable {
        private let lock = NSLock()
        private var deleted = false
        func note(table: String) {
            guard table.hasPrefix("iix_") else { return }
            lock.lock(); deleted = true; lock.unlock()
        }
        var value: Bool { lock.lock(); defer { lock.unlock() }; return deleted }
    }

    /// Forwards to `inner`, reporting each delete's table to `noteDelete`.
    struct DeleteNotingRowStore: RowStore {
        let inner: any RowStore
        let noteDelete: @Sendable (String) -> Void

        func insert(table: String, values: [String: TypedValue]) async throws -> RowHandle {
            try await inner.insert(table: table, values: values)
        }
        func upsert(table: String, values: [String: TypedValue], conflictColumns: [String]) async throws -> RowHandle {
            try await inner.upsert(table: table, values: values, conflictColumns: conflictColumns)
        }
        func update(table: String, values: [String: TypedValue], where predicate: StoragePredicate) async throws -> Int {
            try await inner.update(table: table, values: values, where: predicate)
        }
        func delete(table: String, where predicate: StoragePredicate) async throws -> Int {
            noteDelete(table)
            return try await inner.delete(table: table, where: predicate)
        }
        func query(table: String, where predicate: StoragePredicate?, orderBy: [OrderClause], limit: Int?, offset: Int?) async throws -> [StorageRow] {
            try await inner.query(table: table, where: predicate, orderBy: orderBy, limit: limit, offset: offset)
        }
        func count(table: String, where predicate: StoragePredicate?) async throws -> Int {
            try await inner.count(table: table, where: predicate)
        }
        func querySkipCorrupt(table: String, where predicate: StoragePredicate?, orderBy: [OrderClause], limit: Int?, offset: Int?, columns: [String]?) async throws -> (rows: [StorageRow], skipped: Int) {
            try await inner.querySkipCorrupt(table: table, where: predicate, orderBy: orderBy, limit: limit, offset: offset, columns: columns)
        }
    }

    /// A transaction whose row store marks `iix_` deletes on `flag`.
    struct DeleteFlaggingTransaction: StorageTransaction {
        let inner: any StorageTransaction
        let flag: IIXDeleteFlag
        var rowStore: any RowStore {
            let flag = flag
            return DeleteNotingRowStore(inner: inner.rowStore, noteDelete: { flag.note(table: $0) })
        }
        var blobStore: any BlobStore { inner.blobStore }
        var auditLog: any AuditLog { inner.auditLog }
    }

    /// Forwards everything to `inner`. A delete on the storage-level row store
    /// counts as a direct delete; each transaction that deleted `iix_` rows
    /// counts once when it ends.
    final class DeleteCountingStorage: Storage {
        let inner: any Storage
        let counter: IIXDeleteCounter

        init(inner: any Storage, counter: IIXDeleteCounter) {
            self.inner = inner
            self.counter = counter
        }

        var configuration: EstateConfiguration { inner.configuration }
        var rowStore: any RowStore {
            let counter = counter
            return DeleteNotingRowStore(inner: inner.rowStore, noteDelete: { counter.noteDirect(table: $0) })
        }
        var blobStore: any BlobStore { inner.blobStore }
        var auditLog: any AuditLog { inner.auditLog }
        var observer: any StorageObserver { inner.observer }
        var datasetStore: any DatasetStore { get throws { try inner.datasetStore } }
        func open(schema: SchemaDeclaration) async throws { try await inner.open(schema: schema) }
        func openExisting(schema: SchemaDeclaration) async throws { try await inner.openExisting(schema: schema) }
        func close() async { await inner.close() }
        func transaction<T: Sendable>(isolation: IsolationLevel, _ block: @Sendable (any StorageTransaction) async throws -> T) async throws -> T {
            let flag = IIXDeleteFlag()
            let result = try await inner.transaction(isolation: isolation) { txn in
                try await block(DeleteFlaggingTransaction(inner: txn, flag: flag))
            }
            if flag.value { counter.noteTransaction() }
            return result
        }
        func captureInventorySnapshot(limits: InventorySnapshotLimits) async throws -> InventorySnapshot {
            try await inner.captureInventorySnapshot(limits: limits)
        }
        func currentSchemaVersion() async throws -> Int { try await inner.currentSchemaVersion() }
        func currentSchemaVersion(for kitID: String) async throws -> Int { try await inner.currentSchemaVersion(for: kitID) }
        func renameSchemaKit(from oldKitID: String, to newKitID: String) async throws -> SchemaKitRenameOutcome {
            try await inner.renameSchemaKit(from: oldKitID, to: newKitID)
        }
        func migrate(to schema: SchemaDeclaration) async throws { try await inner.migrate(to: schema) }
    }
}
