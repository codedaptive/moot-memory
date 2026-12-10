import Foundation
import PersistenceKit
import PersistenceKitInMemory
import QueueKit
import SubstrateTypes
import Synchronization
import Testing
@testable import CorpusKit

/// Selects a late transaction by its written table.
private final class LateBusyControl: Sendable {
    let target = Mutex<String?>(nil)
    let failures = Mutex<Int>(0)
    let changes = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
}

/// Shares one transaction's observed tables across its row-store views.
private final class LateWriteTables: Sendable {
    let value = Mutex<Set<String>>([])
}

/// Records written tables while preserving the real transaction's reads and writes.
private struct LateWriteRows: RowStore {
    let inner: any RowStore
    let tables: LateWriteTables

    /// Forward insertion to the transaction's row store.
    func insert(table: String, values: [String: TypedValue]) async throws -> RowHandle {
        tables.value.withLock { _ = $0.insert(table) }
        return try await inner.insert(table: table, values: values)
    }
    /// Record the late-write table, then forward the upsert.
    func upsert(table: String, values: [String: TypedValue], conflictColumns: [String]) async throws -> RowHandle {
        tables.value.withLock { _ = $0.insert(table) }
        return try await inner.upsert(table: table, values: values, conflictColumns: conflictColumns)
    }
    /// Forward updates to the transaction's row store.
    func update(table: String, values: [String: TypedValue], where predicate: StoragePredicate) async throws -> Int {
        try await inner.update(table: table, values: values, where: predicate)
    }
    /// Forward deletes to the transaction's row store.
    func delete(table: String, where predicate: StoragePredicate) async throws -> Int {
        try await inner.delete(table: table, where: predicate)
    }
    /// Forward queries to the transaction's row store.
    func query(table: String, where predicate: StoragePredicate?, orderBy: [OrderClause], limit: Int?, offset: Int?) async throws -> [StorageRow] {
        try await inner.query(table: table, where: predicate, orderBy: orderBy, limit: limit, offset: offset)
    }
    /// Forward counts to the transaction's row store.
    func count(table: String, where predicate: StoragePredicate?) async throws -> Int {
        try await inner.count(table: table, where: predicate)
    }
}

/// Supplies a table-recording row store inside the backend's rollback boundary.
private struct LateWriteTransaction: StorageTransaction {
    let inner: any StorageTransaction
    let tables: LateWriteTables
    var rowStore: any RowStore { LateWriteRows(inner: inner.rowStore, tables: tables) }
    var blobStore: any BlobStore { inner.blobStore }
    var auditLog: any AuditLog { inner.auditLog }
}

/// Fails the selected late transaction before commit; all other storage is real.
private final class LateBusyStorage: Storage {
    let inner: any Storage
    let control: LateBusyControl

    /// Wrap a backend with a table-selected commit fault.
    init(inner: any Storage, control: LateBusyControl) {
        self.inner = inner
        self.control = control
    }

    var configuration: EstateConfiguration { inner.configuration }
    var rowStore: any RowStore { inner.rowStore }
    var blobStore: any BlobStore { inner.blobStore }
    var auditLog: any AuditLog { inner.auditLog }
    var observer: any StorageObserver { inner.observer }
    var datasetStore: any DatasetStore { get throws { try inner.datasetStore } }

    /// Forward schema opening to the backend.
    func open(schema: SchemaDeclaration) async throws { try await inner.open(schema: schema) }
    /// Forward existing-schema opening to the backend.
    func openExisting(schema: SchemaDeclaration) async throws { try await inner.openExisting(schema: schema) }
    /// Close the backend.
    func close() async { await inner.close() }
    /// Roll back a transaction that writes the armed late-write table.
    func transaction<T: Sendable>(isolation: IsolationLevel, _ block: @Sendable (any StorageTransaction) async throws -> T) async throws -> T {
        try await inner.transaction(isolation: isolation) { transaction in
            let tables = LateWriteTables()
            let result = try await block(LateWriteTransaction(inner: transaction, tables: tables))
            if let target = self.control.target.withLock({ $0 }),
               tables.value.withLock({ $0.contains(target) }) {
                self.control.failures.withLock { $0 += 1 }
                self.control.changes.continuation.yield(())
                throw StorageError.backendError(underlying: "database is locked")
            }
            return result
        }
    }
    /// Forward inventory capture to the backend.
    func captureInventorySnapshot(limits: InventorySnapshotLimits) async throws -> InventorySnapshot {
        try await inner.captureInventorySnapshot(limits: limits)
    }
    /// Read the backend's schema version.
    func currentSchemaVersion() async throws -> Int { try await inner.currentSchemaVersion() }
    /// Read the schema version for one kit.
    func currentSchemaVersion(for kitID: String) async throws -> Int { try await inner.currentSchemaVersion(for: kitID) }
    /// Forward schema ownership renaming to the backend.
    func renameSchemaKit(from oldKitID: String, to newKitID: String) async throws -> SchemaKitRenameOutcome {
        try await inner.renameSchemaKit(from: oldKitID, to: newKitID)
    }
    /// Forward migration to the backend.
    func migrate(to schema: SchemaDeclaration) async throws { try await inner.migrate(to: schema) }
}

/// A bounded public-barrier outcome, including a watchdog that cancels the waiter.
private enum LateBusyWaitOutcome: Sendable, Equatable {
    case drained
    case timedOut
    case failed(String)
    case stillWaiting
}

extension CorpusContentEngine {
    /// Install a separate queue without starting a worker; late-busy passes are hand-driven.
    fileprivate func _testInstallLateBusyQueue(_ queue: QueueKit) {
        ingestQueue = queue
    }
}

@Suite("Content drain: late busy writes", .serialized)
struct ContentDrainLateBusyTests {
    /// Pins late-busy tick invalidation and clear-pass recovery, mirroring Rust's
    /// `late_busy_pass_invalidates_progress_until_a_clear_pass_completes`.
    @Test("late-busy passes invalidate progress until a clear pass completes", arguments: ["iix_termfreqs", "corpus_index_state"])
    func lateBusyPassInvalidatesProgressUntilAClearPassCompletes(table: String) async throws {
        let base = InMemoryStorage(configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
        let control = LateBusyControl()
        let storage = LateBusyStorage(inner: base, control: control)
#if CORPUSKIT_STANDALONE_PASSAGES
        try await storage.migrate(to: CorpusSchemaProfile.standaloneDeclaration(passageIndexing: false))
#else
        try await storage.migrate(to: CorpusSchemaProfile.standaloneDeclaration())
#endif
        let source = CorpusDocumentStore(storage: storage)
        let now = Date(timeIntervalSinceReferenceDate: 1_500_000)
        let record = try await source.put("busy store fixture", id: table, now: now)
        let engine = try await CorpusContentEngine(
            storage: storage,
            configuration: try CorpusContentConfiguration(mode: .standalone, indexUnit: .wholeContent),
            source: source, models: [.deterministic])
        let queueStorage = InMemoryStorage(
            configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
        try await PersistenceKitBackend.openSchema(on: queueStorage)
        let queue = QueueKit(backend: PersistenceKitBackend(storage: queueStorage))
        await engine._testInstallLateBusyQueue(queue)
        control.target.withLock { $0 = table }
        try await engine.enqueueChange(
            .upsert(id: record.id, revision: record.revision, digest: record.digest),
            cursor: nil, writeInstant: now)

        for _ in 0..<3 {
            let mark = engine.ingestDrainProgress.withLock { $0.completed }
            #expect(!engine.hasIngestDrainProgress(since: mark))
            do {
                _ = try await engine.drainContentPassOnce()
                Issue.record("\(table): the late-busy pass must throw a store-busy error")
            } catch {
                #expect(CorpusContentEngine.isStoreBusy(error))
            }
            let progress = engine.ingestDrainProgress.withLock { $0 }
            #expect(progress.completed > mark, "preparation finished before the late-busy write")
            #expect(progress.busyFailure == progress.completed)
            #expect(!engine.hasIngestDrainProgress(since: mark),
                    "\(table): ticks invalidated by a late-busy pass must not re-arm the waiter")
            let depth = try await engine.ingestQueueDepth()
            #expect(depth.pending == 1 && depth.inFlight == 0)
            #expect(try await queue.completed(streamID: CorpusContentEngine.encodeStreamID).count == 0)
            #expect(try await !engine.indexedContentIDs().contains(record.id), "no checkpoint committed")
        }
        #expect(control.failures.withLock { $0 } == 3)

        control.target.withLock { $0 = nil }
        let mark = engine.ingestDrainProgress.withLock { $0.completed }
        let pass = try await engine.drainContentPassOnce()
        #expect(pass.claimed == 1 && pass.deferredBusy == 0)
        #expect(engine.hasIngestDrainProgress(since: mark), "clear-pass ticks follow the busy failure")
        let settled = engine.ingestDrainProgress.withLock { $0.completed }
        #expect(!engine.hasIngestDrainProgress(since: settled), "an unchanged attempt mark cannot re-arm")
        let depth = try await engine.ingestQueueDepth()
        #expect(depth.pending == 0 && depth.inFlight == 0)
        #expect(try await queue.completed(streamID: CorpusContentEngine.encodeStreamID).count == 1)
        #expect(try await engine.indexedContentIDs().contains(record.id))
        let hits = try await engine.bm25TopK(query: "busy store fixture", limit: 5)
        #expect(hits.contains { $0.id == record.id }, "the job is searchable once the store clears")
    }

    /// Preparation completes on every pass, but the selected late transaction
    /// always rolls back busy. The public 1-second wait must end within 10 seconds.
    @Test("late-busy writes do not re-arm the live barrier", arguments: ["iix_termfreqs", "corpus_index_state"])
    func lateBusyTimesOutTheLiveBarrier(table: String) async throws {
        let base = InMemoryStorage(configuration: EstateConfiguration(estateID: UUID(), backend: .inMemory))
        let control = LateBusyControl()
        let storage = LateBusyStorage(inner: base, control: control)
#if CORPUSKIT_STANDALONE_PASSAGES
        try await storage.migrate(to: CorpusSchemaProfile.standaloneDeclaration(passageIndexing: false))
#else
        try await storage.migrate(to: CorpusSchemaProfile.standaloneDeclaration())
#endif
        let source = CorpusDocumentStore(storage: storage)
        let now = Date(timeIntervalSinceReferenceDate: 1_500_000)
        let record = try await source.put("busy store fixture text", id: table, now: now)
        let engine = try await CorpusContentEngine(
            storage: storage,
            configuration: try CorpusContentConfiguration(mode: .standalone, indexUnit: .wholeContent),
            source: source, models: [.deterministic])
        control.target.withLock { $0 = table }
        try await engine.enqueueChange(
            .upsert(id: record.id, revision: record.revision, digest: record.digest),
            cursor: nil, writeInstant: now)
        let clock = ContinuousClock()
        await withTaskGroup(of: Void.self) { group in
            group.addTask {
                for await _ in control.changes.stream { return }
            }
            group.addTask { try? await Task.sleep(for: .seconds(10)) }
            _ = await group.next()
            group.cancelAll()
        }
        let reachedLateWrite = control.failures.withLock { $0 } > 0
        let failuresBefore = control.failures.withLock { $0 }
        let started = clock.now
        let outcome = await withTaskGroup(of: LateBusyWaitOutcome.self) { group in
            group.addTask {
                do {
                    try await engine.awaitIngestDrain(timeout: .seconds(1))
                    return .drained
                } catch {
                    if case .drainTimeout? = error as? CorpusKitError { return .timedOut }
                    return .failed(String(describing: error))
                }
            }
            group.addTask {
                try? await Task.sleep(for: .seconds(10))
                return .stillWaiting
            }
            let first = await group.next() ?? .stillWaiting
            group.cancelAll()
            return first
        }
        let elapsed = started.duration(to: clock.now)
        let failuresDuring = control.failures.withLock { $0 } - failuresBefore
        let depth = try await engine.ingestQueueDepth()
        let checkpointed = try await engine.indexedContentIDs().contains(record.id)
        await engine.dropIngestQueue()
        #expect(reachedLateWrite, "the worker reached the selected late write")
        #expect(failuresDuring > 0, "late-busy retries continued during the wait")
        #expect(depth.pending + depth.inFlight == 1, "the same job remains outstanding")
        #expect(!checkpointed, "no checkpoint committed")
        #expect(outcome == .timedOut && elapsed < .seconds(10),
                "\(table): the 1 s barrier kept re-arming past 10 s on late-busy progress; outcome \(outcome), elapsed \(elapsed), late-busy failures during the wait \(failuresDuring)")
    }
}
