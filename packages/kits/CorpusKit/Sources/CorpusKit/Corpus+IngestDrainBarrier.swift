// Corpus+IngestDrainBarrier.swift
//
// Teardown, the drain barrier and the depth probes of the Corpus ingest
// queue (overview: Corpus+IngestEnqueue.swift).

import QueueKit

public extension Corpus {

    /// Tear down the corpus's ingest queue and drain worker.
    ///
    /// Cancels the background workers and AWAITS their exit before releasing
    /// the leases: a cancelled drain pass can still be mid-SQLite-transaction,
    /// and a successor that mounts the same estate file after this returns
    /// must not race that connection (its `PRAGMA journal_mode = WAL` open
    /// fails with "database is locked" if it does). Only after both workers
    /// have exited are the leases released and the queues dropped, so a
    /// torn-down corpus leaves no orphan worker task. Idempotent. Called from
    /// the lifecycle teardown (an orchestrator's `close`) before releasing
    /// the corpus. This is the only teardown that awaits the workers' exit
    /// (S-478): `deinit` cancels the workers and releases the leases but
    /// cannot await, so a host that needs the estate file closed calls this.
    func dropIngestQueue() async {
        ingestDrainWorker?.cancel()
        importDrainWorker?.cancel()
        _ = await ingestDrainWorker?.value
        _ = await importDrainWorker?.value
        ingestDrainWorker = nil
        importDrainWorker = nil
        // Release the leases so another process can take over without waiting out
        // the TTL. No-op if we do not hold them (or there is no lease).
        drainLease?.release()
        drainLease = nil
        importDrainLease?.release()
        importDrainLease = nil
        ingestQueue = nil
        importQueue = nil
    }

    /// Block until the corpus's ingest queue has fully drained — every enqueued
    /// encode job processed and replied — then return. A batch's installed
    /// `onEncoded` callback runs in the process draining it before terminal replies.
    /// Returns promptly on an empty queue and immediately when no queue is mounted.
    /// Successful ingests are searchable after the resident index is published;
    /// blocked jobs need not have been ingested.
    ///
    /// - Parameter timeout: Upper bound on the wait WITHOUT observed progress,
    ///   not on the total wait. QueueKit's drain barrier restarts the window
    ///   only when the encode stream's outstanding count (pending + in-flight)
    ///   falls below the lowest value seen during this wait. The parallel fast
    ///   path replies a whole batch at once, so a batch whose ingest outlasts
    ///   the window times out while it is still working; this waiter has no
    ///   per-job progress signal (SPEC B-31). Defaults to 30 s.
    /// - Throws: `CorpusKitError.drainTimeout` if the outstanding count reaches
    ///   no new low within `timeout`. Any other queue error is rethrown
    ///   unchanged.
    func awaitIngestDrain(timeout: Duration = .seconds(30)) async throws {
        guard let queue = ingestQueue else { return }
        // Stream-scoped barrier: OBSERVE only the ENCODE stream's frontiers
        // (pending + in-flight), never claiming. The shared per-estate queue.sqlite
        // also carries dreaming and signal jobs this encode drainer never
        // processes; a GLOBAL awaitDrain would block on them forever. The claim
        // (drain(stream:)) and the barrier must scope to the SAME stream.
        do {
            try await queue.awaitDrain(stream: Self.encodeStreamID, timeout: timeout)
        } catch {
            throw CorpusKitError.drainAwait(error)
        }
        // Every enqueued job is now ingested (vectors appended under the deferred
        // window). Publish the resident index once so the writes are searchable
        // before this barrier returns — the bulk caller's searchability contract.
        try await publishVectorIndex()
    }

    // MARK: - Depth (read-only status probe)

    /// The corpus ingest drain's outstanding work, as a point-in-time snapshot
    /// for status reporting. Returns `(pending, inFlight)`: `pending` is jobs
    /// work the drain has left; both zero means the drain is idle — everything
    /// enqueued has been encoded and replied.
    ///
    /// Returns `(0, 0)` when no queue is mounted.
    func ingestQueueDepth() async throws -> (pending: Int, inFlight: Int) {
        guard let queue = ingestQueue else { return (0, 0) }
        // Use stream-scoped pending count — counts only encode jobs.
        let pending = try await queue.pendingCount(stream: Self.encodeStreamID)
        // Stream-scoped in-flight count. The shared queue.sqlite carries a second
        // as busy while only import jobs are mid-ingest, so the count is scoped
        // to the encode stream.
        let inFlight = try await queue.inFlightCount(stream: Self.encodeStreamID)
        return (pending, inFlight)
    }

    /// `ingestQueueDepth`. `(pending, inFlight)` scoped to the `"import"` stream
    /// only (both counts are stream-scoped aggregates, so a concurrent live capture's
    /// encode job never inflates the import probe). Both zero means every enqueued
    /// import job has been chunk+BM25-ingested and replied. Read-only; safe to
    /// poll while the import worker runs.
    func importQueueDepth() async throws -> (pending: Int, inFlight: Int) {
        guard let queue = ingestQueue else { return (0, 0) }
        let pending = try await queue.pendingCount(stream: Self.importStreamID)
        let inFlight = try await queue.inFlightCount(stream: Self.importStreamID)
        return (pending, inFlight)
    }
}
