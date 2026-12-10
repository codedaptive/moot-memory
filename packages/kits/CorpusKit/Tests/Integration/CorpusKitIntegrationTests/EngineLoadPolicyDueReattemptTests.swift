// Integration: this drives a real CoreAICallGate's Tasks on its Dispatch executor.
//
// The gate dies for real: a prediction's op is held on `hold` while the run bound's sleep returns at once, so the
// prediction overruns. The load bound's sleep blocks on `hold`, so a re-attempt load never overruns unless the
// test asks for it. `hold` opens only at each test's end.
import Foundation
import Synchronization
import Testing
import CorpusKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

private let modelID = "model-due"
private let deadReason = "model-due: dead since prediction did not return within 30.0 seconds"

/// Bounds whose run bound overruns at once, and whose load bound overruns at once for the first `loadOverruns`
/// load waits and blocks on `hold` after them.
private func bounds(hold: Latch, loadOverruns: Int = 0) -> CoreAICallBounds {
    let overrunsLeft = Mutex(loadOverruns)
    return CoreAICallBounds(load: .seconds(180), lookup: .seconds(45), run: .seconds(30), sleep: { duration in
        if duration == .seconds(30) { return }
        let overrun = overrunsLeft.withLock { left -> Bool in
            guard left > 0 else { return false }
            left -= 1
            return true
        }
        if !overrun { await hold.wait() }
    })
}

/// Marks `gate` dead through a prediction that overruns its bound.
private func killGate(_ gate: CoreAICallGate, hold: Latch) async {
    _ = try? await gate.run("prediction") { await hold.wait(); return 0 }
}

private func policy(now: ContinuousClock.Instant) -> EngineLoadPolicy {
    EngineLoadPolicy(tries: 3, backoff: [.milliseconds(500), .milliseconds(1500)],
                     reattemptInterval: .seconds(60), sleep: { _ in }, now: { now })
}

@Suite("Engine load policy due reattempt")
struct EngineLoadPolicyDueReattemptTests {
    @Test("a gate dead before a due re-attempt installs nothing and calls neither started nor load")
    func deadBeforeDueReattempt() async {
        let hold = Latch()
        let t0 = ContinuousClock.now
        let gate = CoreAICallGate(modelID: modelID, bounds: bounds(hold: hold))
        await killGate(gate, hold: hold)
        let calls = CallCount()
        var startedAt: [ContinuousClock.Instant] = []
        let outcome = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: nil, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            calls.add()
            return 7
        }
        #expect(outcome == nil)
        #expect(calls.value == 0)
        #expect(startedAt.isEmpty)
        await hold.open()
    }

    @Test("a gate that dies during an engine load that returns installs nothing")
    func diesDuringReturningEngineLoad() async {
        let hold = Latch()
        let t0 = ContinuousClock.now
        let gate = CoreAICallGate(modelID: modelID, bounds: bounds(hold: hold))
        let calls = CallCount()
        var startedAt: [ContinuousClock.Instant] = []
        let outcome = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: nil, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            calls.add()
            await killGate(gate, hold: hold)
            return 7
        }
        #expect(outcome == nil)
        #expect(calls.value == 1)
        #expect(startedAt == [t0])
        do {
            _ = try await gate.run("next prediction") { 1 }
            Issue.record("expected a dead model")
        } catch let EncoderError.modelDead(reason) {
            #expect(reason == deadReason)
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        await hold.open()
    }

    @Test("a gate that dies during a refused engine load installs nothing and tries no GPU")
    func diesDuringRefusedEngineLoad() async {
        let hold = Latch()
        let t0 = ContinuousClock.now
        let gate = CoreAICallGate(modelID: modelID, bounds: bounds(hold: hold))
        let calls = CallCount()
        var startedAt: [ContinuousClock.Instant] = []
        let outcome = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: nil, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            calls.add()
            await killGate(gate, hold: hold)
            throw EncoderError.engineRefused("x")
        }
        #expect(outcome == nil)
        #expect(calls.value == 1)
        #expect(startedAt == [t0])
        #expect(gate.deadReason == deadReason)
        await hold.open()
    }

    @Test("a live gate and a due re-attempt move to the engine")
    func liveDueReattemptMoves() async {
        let hold = Latch()
        let t0 = ContinuousClock.now
        let gate = CoreAICallGate(modelID: modelID, bounds: bounds(hold: hold))
        let calls = CallCount()
        var startedAt: [ContinuousClock.Instant] = []
        let outcome = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: nil, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            calls.add()
            return 7
        }
        guard case .moved(let value, let placement)? = outcome else { Issue.record("expected a move"); return }
        #expect(value == 7)
        #expect(placement == .neuralEngine)
        #expect(calls.value == 1)
        #expect(startedAt == [t0])
        await hold.open()
    }

    @Test("a re-attempt that is not due installs nothing and calls neither started nor load")
    func notDue() async {
        let hold = Latch()
        let t0 = ContinuousClock.now
        let gate = CoreAICallGate(modelID: modelID, bounds: bounds(hold: hold))
        let calls = CallCount()
        var startedAt: [ContinuousClock.Instant] = []
        let outcome = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: t0, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            calls.add()
            return 7
        }
        #expect(outcome == nil)
        #expect(calls.value == 0)
        #expect(startedAt.isEmpty)
        await hold.open()
    }

    @Test("after a re-attempt load overran, a due re-attempt installs nothing and calls no load")
    func reattemptsEnded() async {
        let hold = Latch()
        let t0 = ContinuousClock.now
        let gate = CoreAICallGate(modelID: modelID, bounds: bounds(hold: hold, loadOverruns: 1))
        var startedAt: [ContinuousClock.Instant] = []
        _ = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: nil, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            await hold.wait()
            return 7
        }
        #expect(gate.reattemptsEnded)
        #expect(gate.deadReason == nil)
        let calls = CallCount()
        let outcome = await policy(now: t0).dueReattempt(
            requested: .neuralEngine, placement: .fallback(.cpu, reason: "busy"), last: nil, gate: gate,
            started: { startedAt.append($0) }
        ) { _ -> Int in
            calls.add()
            return 7
        }
        #expect(outcome == nil)
        #expect(calls.value == 0)
        #expect(startedAt == [t0])
        await hold.open()
    }
}
