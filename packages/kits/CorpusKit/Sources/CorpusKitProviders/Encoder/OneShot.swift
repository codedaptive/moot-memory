// OneShot.swift
//
// The one-shot that carries the decision of a `CoreAICallGate` bounded wait (the wait:
// `CoreAICallGate+Wait.swift`).

import Synchronization

/// Decides a wait once. The first `finish` wins; a later one (a late op result) is dropped, not kept.
final class OneShot<T: Sendable>: Sendable {
    private struct State {
        var waiter: CheckedContinuation<Outcome<T>, Never>?
        var outcome: Outcome<T>?
    }
    private let state = Mutex(State())

    func install(_ waiter: CheckedContinuation<Outcome<T>, Never>) {
        let decided = state.withLock { state -> Outcome<T>? in
            if state.outcome == nil { state.waiter = waiter }
            return state.outcome
        }
        if let decided { waiter.resume(returning: decided) }
    }

    func finish(_ outcome: Outcome<T>) {
        let waiter = state.withLock { state -> CheckedContinuation<Outcome<T>, Never>? in
            guard state.outcome == nil else { return nil }
            state.outcome = outcome
            defer { state.waiter = nil }
            return state.waiter
        }
        waiter?.resume(returning: outcome)
    }
}
