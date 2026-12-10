// reindexRequired.swift
// The reindex latch's one public function; the latch protocol and its rules are in
// CorpusReindexLatch.swift.

import Foundation
import OSLog
import PersistenceKit
import QueueKit
import SubstrateTypes

/// Mark that a corpus reindex is owed.
///
/// Checks the durable manifest flag first: if a rebuild is already owed,
/// returns immediately without touching the queue. Otherwise enqueues a
/// marker job on the fixed `"reindex"` stream, reads back once to confirm
/// durability, and sets the estate-manifest flag only when the job exists.
/// No argument, no retry loop — one attempt, one verification, then out.
/// N calls from N migration steps produce exactly one queued rebuild.
///
/// because `pendingCount(stream:)` counts only `status = 'new'` rows: once
/// the drainer claims the job ('new' → 'cur') or the job completes ('done'),
/// the count returns 0 and a stream-count guard would fire a second enqueue.
///
/// When the enqueue does not take, prints the deferral line to stdout and
/// returns without error. The daily maintenance duty heals the miss within
/// a day (REINDEX_REQUIRED_MIGRATION_DESIGN §3.4).
///
/// Throws `CorpusKitError.counterExhausted` if the marker job's stamp is
/// refused, before the job is built. That cannot
/// occur for this fresh node-0 generator's first send, but it is passed up
/// rather than trapped.
///
/// Caller preconditions: LocusKit's schema, which declares the `manifest`
/// table, is open on `storage`, and the storage behind `queue` has QueueKit's
/// schema open. CorpusKit never declares LocusKit's table; it only reads and
/// writes the flag row through the caller's open instance.
///
/// - Parameters:
///   - queue: The estate's shared `queue.sqlite`-backed `QueueKit`; its
///     storage has QueueKit's schema open.
///   - storage: The estate storage, open and writable, with LocusKit's schema
///     (its `manifest` table) open on this instance; `rowStore` is used to read
///     and write the manifest flag.
///   - now: The caller's timestamp — this function never calls `Date()`.
public func reindexRequired(queue: QueueKit, storage: any Storage, now: Date) async throws {
    // Step 0: if the manifest flag is already set, a rebuild is already owed.
    // Return immediately without touching the queue. This is the primary dedupe
    // guard — it closes both the claim-window (job is 'cur', pendingCount == 0)
    // and the completion-window (job is 'done', pendingCount == 0) that a
    // stream-count-only guard cannot see.
    //
    // The flag is read by VALUE, not by row presence. Step 4 writes "1"; a
    // rebuild that clears the latch by updating the row's value to "0" rather
    // than deleting the row would otherwise leave a row that reads as "set"
    // forever, and this function would never enqueue another rebuild for the
    // life of the estate. Comparing against "1" makes both clearing styles —
    // delete-the-row and zero-the-value — behave identically. Integer 0/1 is
    // accepted alongside text because the manifest column is untyped in SQLite
    // and a writer may bind either representation.
    let existingFlag = try await storage.rowStore.query(
        table: "manifest",
        where: .eq(Column(table: "manifest", name: "key"), .text(reindexManifestKey)),
        orderBy: [], limit: 1, offset: nil)
    let latchIsSet: Bool = {
        guard let row = existingFlag.first else { return false }
        switch row["value"] {
        case .text(let s): return s == "1"
        case .int(let i): return i != 0
        default: return false
        }
    }()
    if latchIsSet {
        latchLog.info(
            "CorpusReindexLatch: latch already set — rebuild already owed, skipping enqueue"
        )
        return
    }

    // from a prior latch call on this upgrade run. If so, skip straight to the
    // bit-set step — the job acts as the durable backstop.
    var existingCount = try await queue.pendingCount(stream: reindexStreamID)

    if existingCount == 0 {
        // Step 2: enqueue the reindex marker. An enqueue failure is captured
        // and absorbed — the read-back (step 3) is the authoritative check.
        // HLC node 0: upgrade-time stamping is not estate-scoped; an
        // arbitrary low node avoids colliding with the estate's own HLC
        // streams and still produces a monotone timestamp.
        let millis = max(0, EpochMillis.from(now))
        var hlc = HLCGenerator(nodeID: 0)
        let stamp = try sendHLC(&hlc, now: millis)
        let job = Job(
            id: JobID.generate(),
            streamID: reindexStreamID,
            submittedAt: stamp,
            priority: reindexJobPriority,
            payload: reindexJobPayload(),
            extensions: [:]
        )
        // Best-effort: do not propagate an enqueue error. The read-back
        // captures any failure by returning 0 instead of 1.
        try? await queue.send(job)

        // Step 3: read back once. A returned-without-error is not proof of
        // a durable row; the pending count IS.
        existingCount = try await queue.pendingCount(stream: reindexStreamID)
    }

    if existingCount > 0 {
        // Step 4: job confirmed — set the durable manifest flag.
        // Uses the same underlying PersistenceKit rowStore operation that
        // DrawerStore.setMeta uses internally (manifest is a plain key-value
        // table in the estate SQLite).
        _ = try await storage.rowStore.upsert(
            table: "manifest",
            values: [
                "key": .text(reindexManifestKey),
                "value": .text("1")
            ],
            conflictColumns: ["key"]
        )
        latchLog.info(
            "CorpusReindexLatch: reindex latch set — job pending on 'reindex' stream"
        )
    } else {
        // Step 5: enqueue did not take. Leave the manifest flag clear so
        // the next `mootx01 upgrade` retries. Print the deferral line to
        // stdout — not stderr, no error marker, no underlying cause
        // (REINDEX_REQUIRED_MIGRATION_DESIGN §3.4).
        print(
            "  · reindex not scheduled — daily maintenance will rebuild the index.\n"
            + "    Search results may be incomplete until it completes."
        )
    }
}
