// Corpus+IngestMount.swift
//
// Mount of the Corpus ingest queue and its encode and import drain workers
// (overview: Corpus+IngestEnqueue.swift).

import Foundation
import PersistenceKit
import PersistenceKitInMemory
import PersistenceKitSQLite
import QueueKit

public extension Corpus {

    // MARK: - Mount / drop

    /// Mount the corpus's dedicated ingest queue and start its drain worker.
    ///
    /// Idempotent: re-mounting an already-mounted corpus is a no-op (the
    /// existing queue and worker are kept). An orchestrator calls this at
    /// provision; otherwise `enqueueIngest` mounts it lazily on first use.
    ///
    /// Backend selection follows the estate's durability:
    ///   - SQLite estate → the SHARED encrypted `queue.sqlite` beside the estate.
    ///     `storage.configuration.queueSibling("queue.sqlite")` derives the sibling
    ///     config (same path directory, same encryption key). A `PersistenceKitBackend`
    ///     over this sibling is the encode queue for all streams.
    ///   - InMemory estate → a transient in-memory PersistenceKit-backed queue.
    ///     The estate itself is ephemeral, so there is nothing to persist or recover.
    ///     A fixed estate UUID keeps the engine free of UUID() nondeterminism.
    ///
    /// - Throws: A storage/schema error if the queue backend cannot be opened.
    func mountIngestQueue() async throws {
        guard ingestQueue == nil else { return }  // idempotent
        let backend: any QueueBackend
        var newLease: DrainLease? = nil

        let cfg = storage.configuration
        if case .sqlite = cfg.backend {
            // Derive the sibling config: same directory, same encryption key.
            // `queueSibling` is deterministic — same estate → same sibling UUID
            // and path — so all processes that open the estate share one queue.sqlite.
            let siblingCfg = try cfg.queueSibling(filename: "queue.sqlite")
            let qs = try SQLiteStorage(configuration: siblingCfg)
            try await PersistenceKitBackend.openSchema(on: qs)
            backend = PersistenceKitBackend(storage: qs)

            // Stream-keyed drain lease beside the estate directory: keyed on
            // `"encode"` so it holds its own lease on the same queue.sqlite and drains
            // independently of any other stream's lease.
            // Instance token = PID + this Corpus's ObjectIdentifier, preventing PID-
            // reuse impersonation after a crash.
            let estateDir = siblingCfg.backend.sqliteURLForShards!.deletingLastPathComponent()
            newLease = DrainLease(
                directory: estateDir,
                stream: "encode",
                instanceToken: "\(ObjectIdentifier(self))"
            )
            // independently (see importStreamID).
            importDrainLease = DrainLease(
                directory: estateDir,
                stream: "import",
                instanceToken: "\(ObjectIdentifier(self))"
            )
            // The import drainer's OWN connection to the same queue.sqlite (see
            // the `importQueue` property doc). A declaration registers per storage
            // instance, so this connection opens QueueKit's schema itself, as `qs`
            // does above; the tables already exist and the open creates nothing new.
            let importQS = try SQLiteStorage(configuration: siblingCfg)
            try await PersistenceKitBackend.openSchema(on: importQS)
            let importBackend = PersistenceKitBackend(storage: importQS)
            let iq = QueueKit(backend: importBackend)
            iq.estateTag = "corpus_import"
            importQueue = iq
        } else {
            // In-memory estate: transient queue, no crash recovery, no cross-process
            // lease. A fixed estate UUID keeps the engine deterministic (no UUID()).
            let qs = InMemoryStorage(configuration: EstateConfiguration(
                estateID: Self.ingestQueueStoreID,
                backend: .inMemory))
            try await PersistenceKitBackend.openSchema(on: qs)
            backend = PersistenceKitBackend(storage: qs)
            // In-memory estates are single-process — no cross-process lease needed.
        }
        let queue = QueueKit(backend: backend)
        queue.estateTag = "corpus_encode"
        ingestQueue = queue
        drainLease = newLease

        // Poll worker (near-realtime, load-robust). Each pass drains ONLY the
        // that share the queue.sqlite. The pass only
        // drains while this process holds the encode drain lease. Cancelled in
        // `dropIngestQueue`.
        //
        // The worker resolves `self` for ONE pass at a time and releases it
        // before sleeping. A strong capture across the loop would make the
        // corpus its own owner: a host that released its last reference without
        // calling `dropIngestQueue` would leave this task ingesting under a
        // corpus nobody can reach any more. With the per-pass resolve the last
        // release runs `deinit`, which cancels the task; the next resolve fails
        // in any case and the task returns. `deinit` does not await the task: a
        // pass in flight at the release finishes first, and the last reference
        // drops on this task when it ends. Only `dropIngestQueue` awaits the
        // task's exit (S-478).
        let worker = Task { [weak self] in
            var state = DrainLoopState()
            while !Task.isCancelled {
                guard let next = await self?.ingestDrainPass(state) else { return }
                state = next.state
                if next.pause > .zero { try? await Task.sleep(for: next.pause) }
            }
        }
        ingestDrainWorker = worker

        // lease, own task. Claims only bulk-import jobs and processes them via
        // ingestBatchImport (chunk + BM25, no embed/train). Daily-driving encode
        // jobs above are untouched. Same per-pass resolve as the encode worker.
        let importWorker = Task { [weak self] in
            var state = DrainLoopState()
            while !Task.isCancelled {
                guard let next = await self?.importDrainPass(state) else { return }
                state = next.state
                if next.pause > .zero { try? await Task.sleep(for: next.pause) }
            }
        }
        importDrainWorker = importWorker
    }

    /// Fixed estate identity for the transient in-memory ingest-queue backend.
    /// The backend is per-Corpus and never shared, so the id is cosmetic; a
    /// constant avoids UUID() nondeterminism in the engine. InMemory estates do not persist,
    /// so cross-session identity does not matter.
    private static var ingestQueueStoreID: UUID {
        // swiftlint:disable:next force_unwrapping — compile-time constant UUID literal
        UUID(uuidString: "C0B0C0DE-0000-0000-0000-000000000000")!
    }
}
