// CoreAICallBounds.swift
//
// How long a Core AI call may take before its caller stops waiting
// (`CoreAICallGate`), and the timer that measures it. The live bounds are far
// above any load or prediction the encoders need: they exist only to end a
// call that never returns (the likely cause of a daemon wedge after GPU
// out-of-memory errors, S-617).

import Dispatch
import Synchronization

/// The bounds of one model's Core AI calls and the timer that waits them out.
/// Tests pass their own value; nothing reads a process-wide one.
struct CoreAICallBounds: Sendable {
    /// One unit attempt of a load or an engine re-attempt.
    let load: Duration
    /// An entrypoint lookup for a shape not looked up before.
    let lookup: Duration
    /// One prediction.
    let run: Duration
    /// Waits out a bound; returns when it has passed, throws when cancelled.
    let sleep: @Sendable (Duration) async throws -> Void

    /// A load attempt compiles every entrypoint of the asset, and on the
    /// engine also reads this process's log (`CoreAIEngineGuard`) and looks up
    /// the probe entrypoint; the measured loads take seconds, so three minutes
    /// is spent only by a load that is not coming back.
    static let liveLoad: Duration = .seconds(180)
    /// A lookup reads a function the load already specialised; it takes
    /// milliseconds, so 30 seconds means it is stuck.
    static let liveLookup: Duration = .seconds(30)
    /// The largest planned batch predicts in well under a second; 30 seconds
    /// means the prediction is stuck, not slow.
    static let liveRun: Duration = .seconds(30)

    /// The product's bounds, timed by a Dispatch timer.
    static let live = CoreAICallBounds(
        load: liveLoad, lookup: liveLookup, run: liveRun, sleep: { try await dispatchSleep($0) })

    /// Waits `duration` on a Dispatch timer on `CoreAITimerExecutor`'s queue, not
    /// `Task.sleep`, whose wake-up runs on queues the runtime picks: the timer
    /// must fire even when stuck calls have used up the constrained thread limit.
    /// Cancellation ends the wait at once with `CancellationError`.
    static func dispatchSleep(_ duration: Duration) async throws {
        let wait = DispatchTimerWait()
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, any Error>) in
                wait.install(continuation)
                if Task.isCancelled { wait.end(CancellationError()) }
                let (seconds, attoseconds) = duration.components
                CoreAITimerExecutor.shared.queue.asyncAfter(deadline: .now() + Double(seconds) + Double(attoseconds) * 1e-18) {
                    wait.end(nil)
                }
            }
        } onCancel: {
            wait.end(CancellationError())
        }
    }
}

/// One timer wait, resumed once by whichever comes first: the timer (no
/// error) or the cancellation (`CancellationError`), even one that came before
/// the continuation was installed.
private final class DispatchTimerWait: Sendable {
    private struct State {
        var continuation: CheckedContinuation<Void, any Error>?
        var ended = false
        var error: (any Error)?
    }
    private let state = Mutex(State())

    func install(_ continuation: CheckedContinuation<Void, any Error>) {
        let (ended, error) = state.withLock { state -> (Bool, (any Error)?) in
            if !state.ended { state.continuation = continuation }
            return (state.ended, state.error)
        }
        if ended { resume(continuation, error) }
    }

    func end(_ error: (any Error)?) {
        let continuation = state.withLock { state -> CheckedContinuation<Void, any Error>? in
            guard !state.ended else { return nil }
            state.ended = true
            state.error = error
            defer { state.continuation = nil }
            return state.continuation
        }
        if let continuation { resume(continuation, error) }
    }

    private func resume(_ continuation: CheckedContinuation<Void, any Error>, _ error: (any Error)?) {
        if let error { continuation.resume(throwing: error) } else { continuation.resume() }
    }
}
