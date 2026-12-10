// CorpusReindexLatch.swift
//
// The "reindex owed" snap-fit latch. Called at the tail of every migration
// that invalidates the dense float embedding lane. Takes no argument — the
// function can only set the latch, never clear it. Clearing happens only
// after a successful rebuild completes.
//
// Protocol (REINDEX_REQUIRED_MIGRATION_DESIGN §3.2):
//   0. Read the manifest flag. If already set, a rebuild is already owed —
//      return immediately without touching the queue.
//   1. Check the reindex stream: if a pending ('new') job already exists,
//      go straight to the bit-set step.
//   2. Stamp and enqueue a reindex marker job. The enqueue is best-effort
//      (errors captured, not thrown); a stamp refusal is thrown.
//   3. Read back once — a call that returns without erroring is not proof
//      of a durable row.
//   4. Job confirmed: set the durable manifest flag.
//   5. No job: leave the flag clear, print the deferral line.
//
// Rules (§3.2):
//     `pendingCount(stream:)` counts only `status = 'new'` rows; once the
//     drainer claims the job ('new' → 'cur') or the job completes ('done'),
//     it returns 0 and a naive stream-count guard would fire a second enqueue.
//     The manifest flag is the durable "rebuild owed" record and is cleared
//     only by a successful rebuild; checking it first closes both the
//     claim-window and the completion-window.
//   • Enqueue first, record after. Bit-without-job is the silent failure.
//   • Verify by read-back, not by trusting the enqueue return value.
//   • No retry loop. The shape reads like it wants a `while`; one attempt
//     only, then out.
//   • Called at the tail of a sequential migration train. N steps produce
//     exactly one rebuild. Concurrent callers are outside the documented
//     contract; window (iii) is not addressed here.
//   • Cleared only by a successful rebuild — never here.
//
// The latch's one public function, `reindexRequired`, is in reindexRequired.swift;
// this file holds its log, stream, manifest key, job payload and priority.

import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import QueueKit
import SubstrateTypes

// OSLog category matches the CorpusKit convention (category = module name).
internal let latchLog = Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CorpusKit")

/// reindex marker jobs to a single well-known stream. Dedupe is performed via
/// NOT prevent duplicate jobs because the queue backend deduplicates only by
/// job ID (primary key), not by stream.
internal let reindexStreamID = StreamID(rawValue: "reindex")

/// The raw key written into the estate's `manifest` table when a reindex is
/// owed. Written via `storage.rowStore` (the same PersistenceKit surface
/// `DrawerStore.setMeta` uses internally). Cleared only when a successful
/// rebuild completes — not by this function.
internal let reindexManifestKey = "corpus_reindex_required"

/// JSON payload for the reindex marker job. Opaque to QueueKit; the drain
/// worker interprets it. The job requests a full reindex across all four providers;
/// per-slot scope (§5.2) is not requested here.
internal func reindexJobPayload() -> Data {
    Data(#"{"kind":"full_reindex"}"#.utf8)
}

/// Priority for the reindex marker job. Outranks routine encode work (50)
/// so recall quality is restored promptly after a migration, without
/// starving active ingest.
///
/// Per REINDEX_REQUIRED_MIGRATION_DESIGN §3.3: "Priority needs choosing:
/// a post-migration rebuild should outrank routine encode work, since recall
/// is degraded until it completes, without starving ingest of memories the
/// user is actively writing." Encode work runs at 50; reindex chosen at 80.
internal let reindexJobPriority = 80
