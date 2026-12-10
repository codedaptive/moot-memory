// CorpusContentEngine+QueueDrainWorker.swift
//
// One pass of the content drain worker loop and its busy backoff
// (overview: CorpusContentEngine+QueueDrainPass.swift).

import Foundation
import OSLog
import QueueKit

public extension CorpusContentEngine {

    // MARK: - Drain worker

    /// One pass of the engine's drain loop: lease bookkeeping, one
    /// `drainContentPassOnce`, then the deferred resident-index publish once
    /// a burst has drained to empty. Returns the updated bookkeeping and the
    /// pause before the next pass (nothing mid-burst, the standby interval
    /// while another process holds the lease, the poll cadence otherwise).
    /// The worker task holds `self` only for the pass (see `mountIngestQueue`).
    internal func contentDrainPass(_ input: DrainLoopState) async -> (state: DrainLoopState, pause: Duration) {
        var state = input
        if let lease = drainLease {
            let now = Date()
            let refreshDue = state.heldLeaseAt.map {
                now.timeIntervalSince($0) >= leaseRefreshInterval
            } ?? true
            if refreshDue {
                let entering = DrainLoopState.enteredHolding(state, now: now)
                if lease.tryAcquire(now: now) {
                    state.heldLeaseAt = now
                    // Reclaim orphaned "cur" jobs each time this drainer enters
                    // the holding state (see `DrainLoopState.enteredHolding`).
                    #if DEBUG
                    if entering, drainLeaseObserver != nil {
                        drainLeaseObservation.holdingEntries += 1
                    }
                    #endif
                    if entering, let queue = ingestQueue {
                        do {
                            #if DEBUG
                            // Count the actual invocation, including a throwing attempt.
                            if drainLeaseObserver != nil { drainLeaseObservation.reclaimRuns += 1 }
                            #endif
                            let n = try await queue.reclaimInFlight(stream: Self.encodeStreamID)
                            #if DEBUG
                            if drainLeaseObserver != nil { drainLeaseObservation.reclaimedJobs += n }
                            #endif
                            if n > 0 {
                                contentEngineLog.info(
                                    "content drain lease acquired: reclaimed \(n) orphaned in-flight job(s)")
                            }
                        } catch {
                            contentEngineLog.error(
                                "content drain lease acquired: reclaimInFlight failed: \(error, privacy: .public)")
                        }
                    }
                    #if DEBUG
                    // Publish after reclaim settles so the entry snapshot includes its result.
                    if entering { drainLeaseObserver?(drainLeaseObservation) }
                    #endif
                } else {
                    state.heldLeaseAt = nil
                    #if DEBUG
                    if let observer = drainLeaseObserver {
                        drainLeaseObservation.standbyPolls += 1
                        observer(drainLeaseObservation)
                    }
                    #endif
                    return (state, drainStandbyPause)
                }
            } else if let held = state.heldLeaseAt,
                      now.timeIntervalSince(held) >= leaseRefreshInterval {
                lease.heartbeat(now: now)
                state.heldLeaseAt = now
            }
        }
        do {
            let pass = try await drainContentPassOnce()
            if pass.deferredBusy > 0 {
                // Some jobs went back to pending because the store was busy.
                // Anything else the pass indexed still needs its publish.
                if pass.claimed > pass.deferredBusy { state.pendingPublish = true }
                // The pause is computed before `state` is returned: the tuple
                // would otherwise capture `state` ahead of the backoff update.
                let pause = busyPause(&state, "\(pass.deferredBusy) job(s) left pending")
                return (state, pause)
            }
            state.busyBackoff = nil
            if pass.claimed > 0 {
                state.pendingPublish = true
                return (state, .zero)
            }
            if state.pendingPublish {
                try await publishVectorIndex()
                state.pendingPublish = false
            }
        } catch {
            if Self.isStoreBusy(error) {
                // The pass released its claimed jobs; wait out the lock.
                let pause = busyPause(&state, "pass abandoned: \(error)")
                return (state, pause)
            }
            state.busyBackoff = nil
            contentEngineLog.error("content drain loop error: \(error, privacy: .public)")
        }
        return (state, .milliseconds(15))
    }

    /// Advance the worker's busy backoff and say so: the next pause in the
    /// doubling sequence, recorded in `state` so a consecutive busy pass
    /// doubles it again.
    private func busyPause(_ state: inout DrainLoopState, _ what: String) -> Duration {
        let pause = Self.nextBusyBackoff(after: state.busyBackoff)
        state.busyBackoff = pause
        contentEngineLog.info(
            "content drain: store busy — \(what, privacy: .public); retrying in \(Int(pause / .milliseconds(1)), privacy: .public) ms")
        return pause
    }
}
