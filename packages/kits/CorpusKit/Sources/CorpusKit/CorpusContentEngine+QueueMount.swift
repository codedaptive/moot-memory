// CorpusContentEngine+QueueMount.swift
//
// Mount and drop of the engine's encode queue and drain worker
// (overview: CorpusContentEngine+QueueDrainPass.swift).

import Foundation
import PersistenceKit
import PersistenceKitInMemory
import PersistenceKitSQLite
import QueueKit

public extension CorpusContentEngine {

    #if DEBUG
    /// Install a nonblocking test observer and start a fresh observation window.
    internal func setDrainLeaseObserver(
        _ observer: (@Sendable (ContentDrainLeaseObservation) -> Void)?
    ) {
        drainLeaseObservation = ContentDrainLeaseObservation()
        drainLeaseObserver = observer
    }
    #endif

    /// Fixed store UUID for the in-memory queue backend (deterministic).
    private static var contentQueueStoreID: UUID {
        UUID(uuidString: "3D1FB0A5-52C6-4E7A-9B1B-6E1D5C0A7A42")!
    }

    // MARK: - Mount / drop

    /// Mount the engine's ingest queue and start its drain worker.
    /// Idempotent. Backend selection: SQLite estates share the encrypted sibling
    /// queue.sqlite; in-memory estates get a transient queue.
    func mountIngestQueue() async throws {
        guard ingestQueue == nil else { return }
        let backend: any QueueBackend
        var newLease: DrainLease? = nil
        var committedQueue: PersistenceKitBackend? = nil

        let cfg = storage.configuration
        if case .sqlite = cfg.backend {
            let siblingCfg = try cfg.queueSibling(filename: "queue.sqlite")
            let qs = try SQLiteStorage(configuration: siblingCfg)
            try await PersistenceKitBackend.openSchema(on: qs)
            backend = PersistenceKitBackend(storage: qs)
            committedQueue = try await Self.committedQueueReader(on: qs.configuration)
            let estateDir = siblingCfg.backend.sqliteURLForShards!.deletingLastPathComponent()
            newLease = DrainLease(
                directory: estateDir,
                stream: "encode",
                instanceToken: "\(ObjectIdentifier(self))")
        } else {
            let qs = InMemoryStorage(configuration: EstateConfiguration(
                estateID: Self.contentQueueStoreID,
                backend: .inMemory))
            try await PersistenceKitBackend.openSchema(on: qs)
            backend = PersistenceKitBackend(storage: qs)
        }
        let queue = QueueKit(backend: backend)
        queue.estateTag = "corpus_encode"
        ingestQueue = queue
        ingestCommittedQueue = committedQueue
        drainLease = newLease
        #if DEBUG
        drainLeaseObservation = ContentDrainLeaseObservation()
        #endif

        // The worker resolves `self` for ONE pass at a time and releases it
        // before sleeping: the engine is never
        // its own owner, so a host that releases its last reference without
        // calling `dropIngestQueue` still gets `deinit`, and this task returns.
        // `deinit` stops this task but does not await it: a pass in flight at
        // the release finishes first. Only `dropIngestQueue` awaits its exit
        // (S-478).
        ingestDrainWorker = Task { [weak self] in
            var state = DrainLoopState()
            while !Task.isCancelled {
                guard let next = await self?.contentDrainPass(state) else { return }
                state = next.state
                if next.pause > .zero { try? await Task.sleep(for: next.pause) }
            }
        }
    }

    /// Tear down the queue and drain worker; awaits worker exit before
    /// releasing the lease (a successor process must not race the SQLite
    /// connection). The only teardown that awaits the worker's exit (S-478):
    /// `deinit` cancels it without waiting, so a host that needs the estate
    /// file closed calls this. Idempotent.
    func dropIngestQueue() async {
        ingestDrainWorker?.cancel()
        _ = await ingestDrainWorker?.value
        ingestDrainWorker = nil
        drainLease?.release()
        drainLease = nil
        ingestQueue = nil
        ingestCommittedQueue = nil
    }

    /// Open a second connection to the SQLite queue file at `configuration`. It
    /// only reads, and SQLite shows another connection's rows only once they
    /// commit, so its counts are the committed queue state. `openExisting`
    /// registers the declaration without DDL; the queue's own opener created it.
    internal static func committedQueueReader(on configuration: EstateConfiguration) async throws -> PersistenceKitBackend {
        let reader = try SQLiteStorage(configuration: configuration)
        try await reader.openExisting(schema: QueueKitSchema.declaration())
        return PersistenceKitBackend(storage: reader)
    }

    /// Install (or clear) the `onEncoded` coordination callback. The second
    /// parameter is the queue session id that tagged the drain unit's batch
    /// claim — the A2 encode-completion marker's `session=<id>` bracket. The
    /// third is the encode-end instant, read once from `drainClock` after the
    /// unit's batch commits (S-521).
    func setOnEncoded(_ callback: (@Sendable ([String], String, Date) async -> Void)?) {
        onEncoded = callback
    }
}
