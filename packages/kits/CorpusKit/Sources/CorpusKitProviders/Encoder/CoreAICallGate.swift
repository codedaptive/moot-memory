// CoreAICallGate.swift
//
// Bounds every Core AI call of one loaded model and keeps its dead mark. The
// caller waits on one continuation, resumed once by whichever comes first:
// the call, the bound's timer, or the caller's cancellation. Core AI calls
// cannot be cancelled, so a call that loses is left running on its own
// thread off the cooperative pool and its late result is dropped. Not a task
// group or `async let`: structured concurrency would wait for the stuck call.
// The entry points are `nonisolated(nonsending)` and the wait runs under a
// result reaches an actor caller with every cooperative-pool thread held
// (CoreAICallGatePoolHeldTests). After the wait the caller continues on its
// caller's executor (the pool for a nonisolated caller, such as the first load).
//

import Dispatch
import OSLog
import Synchronization
import CorpusKit
import MootProductIdentity

/// One loaded model's bounded Core AI calls and its dead mark (final for that model).
final class CoreAICallGate: Sendable {
    private struct Marks {
        var dead: String?
        var reattemptsEnded = false
    }

    private let modelID: String
    private let bounds: CoreAICallBounds
    private let marks = Mutex(Marks())

    /// Runs the Core AI calls and the lookups (SE-0417), never the timers. The default, one shared executor on a
    /// concurrent Dispatch queue, is the only one the product uses: a load holds a thread through its synchronous
    /// steps and a stuck call holds one for good, which must never be a pool thread. A test binds its own
    /// (`CoreAICallGate.$executor.withValue`) to stand in for it.
    @TaskLocal static var executor: any TaskExecutor =
        DispatchTaskExecutor(DispatchQueue(label: "CorpusKit.CoreAICall", attributes: .concurrent))
    /// Runs the overrun timers. The default, `CoreAITimerExecutor.shared`, is the only one the product uses; a test
    /// binds a stand-in (`CoreAICallGate.$timerExecutor.withValue`).
    @TaskLocal static var timerExecutor: any TaskExecutor = CoreAITimerExecutor.shared
    /// thread held (CoreAICallGatePoolHeldTests). A serial queue with no target targets the overcommit root queue
    /// (`CoreAITimerExecutor` cites libdispatch), which starts a thread past the constrained limit that stuck Core
    /// AI calls use up.
    static let waitExecutor = DispatchTaskExecutor(DispatchQueue(label: "CorpusKit.CoreAICallWait"))
    private static let log = Logger(subsystem: MootProductIdentity.Logging.subsystem, category: "CorpusKit")

    init(modelID: String, bounds: CoreAICallBounds) {
        self.modelID = modelID
        self.bounds = bounds
    }

    /// nil while the model is live; the cause once it is dead.
    var deadReason: String? { marks.withLock { $0.dead } }

    /// True once a re-attempt load overran; the model stays live but never re-attempts again.
    var reattemptsEnded: Bool { marks.withLock { $0.reattemptsEnded } }

    /// A prediction: `.modelDead` at once when dead; `op`'s error, a `CancellationError` included (the model is
    /// then dead), is rethrown unchanged this once; the caller's own cancellation throws `CancellationError` and
    /// marks nothing; an overrun of `bounds.run` marks the model dead and throws `.deadlineExceeded`.
    nonisolated(nonsending) func run<T: Sendable>(_ step: String, _ op: @escaping @Sendable () async throws -> T)
        async throws -> T {
        try requireLive()
        let outcome: Outcome<T> = await Self.decide(bound: bounds.run, sleep: bounds.sleep, launch: Self.task(op))
        if case .failure(let error) = outcome { markDead(since: "\(step) threw an error", error: error) }
        return try outcome.get(modelID, step, bounds.run) { markDead(since: $0, error: nil) }
    }

    /// An entrypoint lookup, its synchronous `op` run on the gate's executor, never on the caller's (the wait is on
    /// `waitExecutor`, the result on the caller's): `.modelDead` at once when dead; an overrun of `bounds.lookup`
    /// marks the model dead and throws `.deadlineExceeded`; `op`'s error (a missing entrypoint is the asset's
    /// fault) is rethrown, marking nothing.
    nonisolated(nonsending) func lookup<T: Sendable>(_ step: String, _ op: @escaping @Sendable () throws -> T)
        async throws -> T {
        try requireLive()
        // Left running when it overruns: Core AI's lookup cannot be cancelled.
        let outcome: Outcome<T> = await Self.decide(bound: bounds.lookup, sleep: bounds.sleep, launch: Self.task(op))
        return try outcome.get(modelID, step, bounds.lookup) { markDead(since: $0, error: nil) }
    }

    /// A re-attempt load: `.modelDead` at once when dead (`op` never called, no bound armed, re-attempts not
    /// ended); an overrun of `bounds.load` ends re-attempts and throws `.deadlineExceeded`; the model stays live.
    /// `op`'s error is rethrown unchanged.
    nonisolated(nonsending) func reattemptLoad<T: Sendable>(
        _ step: String, _ op: @escaping @Sendable () async throws -> T
    ) async throws -> T {
        try requireLive()
        let outcome: Outcome<T> = await Self.decide(bound: bounds.load, sleep: bounds.sleep, launch: Self.task(op))
        return try outcome.get(modelID, step, bounds.load) { _ in marks.withLock { $0.reattemptsEnded = true } }
    }

    /// A first load, before any gate exists: an overrun of `bound` throws `.deadlineExceeded` naming `asset`;
    /// `op`'s error is rethrown unchanged.
    nonisolated(nonsending) static func load<T: Sendable>(
        asset: String, bound: Duration, sleep: @escaping @Sendable (Duration) async throws -> Void,
        _ op: @escaping @Sendable () async throws -> T
    ) async throws -> T {
        try await decide(bound: bound, sleep: sleep, launch: task(op)).get(asset, "load", bound) { _ in }
    }

    private func requireLive() throws {
        if let dead = deadReason { throw EncoderError.modelDead(dead) }
    }

    /// Marks the model dead once. The dead text names only the cause; a runtime error's own text is logged here
    /// and never put in it, so the dead error cannot read as an engine refusal.
    private func markDead(since cause: String, error: (any Error)?) {
        let reason = "\(modelID): dead since \(cause)"
        let first = marks.withLock { marks -> Bool in
            guard marks.dead == nil else { return false }
            marks.dead = reason
            return true
        }
        guard first else { return }
        Self.log.fault("encoder: \(reason, privacy: .public)\(error.map { ": \($0)" } ?? "", privacy: .public)")
    }
}
