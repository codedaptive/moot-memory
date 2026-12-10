// EngineLoadPolicy+DueReattempt.swift
//
// One due re-attempt of a model on a fallback, under its gate: the checks
// before the re-attempt, the re-attempt itself, and the dead check after it.
// `CoreAIEntrypointActor.reattemptEngine` runs it and installs its outcome.

import CorpusKit

extension EngineLoadPolicy {
    /// Re-attempt the engine for a model that requested `requested` and is
    /// at `placement`, when one is due, each attempt a `load` bounded by the
    /// gate's load bound (`CoreAICallGate.reattemptLoad`).
    ///
    /// Reads `now()` once. Returns nil, with nothing to install, and calls
    /// neither `started` nor `load` when `gate` is dead (dead is final), when
    /// a re-attempt load has overrun its bound (`gate.reattemptsEnded`), or
    /// when no re-attempt is due (`reattemptDue`). Otherwise it calls
    /// `started` with that instant before its first suspension, then
    /// re-attempts (`reattempt`), reading `gate.deadReason` before each
    /// attempt: a model that dies during the re-attempt (a concurrent call
    /// marks it) starts no further load. After the re-attempt it returns nil
    /// when the gate is dead (the gate logged the fault when it marked the
    /// model), else the re-attempt's outcome.
    ///
    /// The window: a death the gate records after that end check is not
    /// seen here. The caller installs the outcome; the gate keeps its dead
    /// mark, and the next run throws `EncoderError.modelDead`.
    func dueReattempt<T: Sendable>(
        requested: ComputePlacement.Unit, placement: ComputePlacement, last: ContinuousClock.Instant?,
        gate: CoreAICallGate, started: (ContinuousClock.Instant) -> Void,
        isolation: isolated (any Actor)? = #isolation,
        _ load: @escaping @Sendable (ComputePlacement.Unit) async throws -> T
    ) async -> EngineReattemptOutcome<T>? {
        let now = self.now()
        guard gate.deadReason == nil, !gate.reattemptsEnded,
              reattemptDue(requested: requested, placement: placement, last: last, now: now) else {
            return nil
        }
        started(now)
        let outcome = await reattempt(from: placement, deadReason: { gate.deadReason }, isolation: isolation) { unit in
            try await gate.reattemptLoad("load on \(unit.rawValue)") { try await load(unit) }
        }
        return gate.deadReason == nil ? outcome : nil
    }
}
