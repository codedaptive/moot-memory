// Integration: this drives the gate's real Tasks on its Dispatch executor.
//
// Whether the gate launched an op is decided by a probe, not by a count: the op closure is the probe's only
// holder, and a launched Task keeps its closure until the op returns. The dead test's ops wait on a latch it
// opens only at its end, so a probe still alive right after a call returns means a load was launched; the live
// control opens its latch before it reads the load's result.
import Foundation
import Testing
import CorpusKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

private func bounds(_ recorder: DurationRecorder = DurationRecorder(),
                    sleep: @escaping @Sendable (Duration) async throws -> Void) -> CoreAICallBounds {
    CoreAICallBounds(load: .seconds(180), lookup: .seconds(45), run: .seconds(30), sleep: { duration in
        recorder.add(duration)
        try await sleep(duration)
    })
}

private final class Probe: Sendable {}

/// Watches, through a weak reference, the probe held only by the op it builds.
private final class ProbeWatch: @unchecked Sendable {
    private let lock = NSLock()
    private weak var probe: Probe?

    var isAlive: Bool { lock.withLock { probe != nil } }

    /// An op that alone holds a new probe: it opens `started`, waits on `hold`, then returns 2.
    func op(holding hold: Latch, started: Latch? = nil) -> @Sendable () async -> Int {
        let probe = Probe()
        lock.withLock { self.probe = probe }
        return {
            await started?.open()
            await hold.wait()
            return withExtendedLifetime(probe) { 2 }
        }
    }
}

@Suite("Core AI call gate dead reattempt")
struct CoreAICallGateDeadReattemptTests {
    @Test("a dead gate calls neither the next re-attempt load nor its timer")
    func deadGateSkipsReattemptLoadAndTimer() async {
        let stall = AsyncStall()
        let release = Latch()
        let durations = DurationRecorder()
        let gate = CoreAICallGate(modelID: "model-retry", bounds: bounds(durations) { duration in
            // The run bound overruns once the prediction has started. A load bound is never armed on a dead gate;
            // if one were, it returns at once, so the load overruns and the test fails rather than waits.
            if duration == .seconds(30) { await stall.started.wait() }
        })
        await #expect(throws: EncoderError.self) {
            _ = try await gate.run("prediction") { await stall.wait(); return 1 }
        }
        let reload = ProbeWatch()
        do {
            _ = try await gate.reattemptLoad("reload", reload.op(holding: release))
            Issue.record("expected a dead model")
        } catch let EncoderError.modelDead(reason) {
            #expect(reason == "model-retry: dead since prediction did not return within 30.0 seconds")
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(!reload.isAlive)
        #expect(durations.values == [.seconds(30)])
        let next = ProbeWatch()
        do {
            _ = try await gate.run("next prediction", next.op(holding: release))
            Issue.record("expected a dead model on the next prediction")
        } catch let EncoderError.modelDead(reason) {
            #expect(reason == "model-retry: dead since prediction did not return within 30.0 seconds")
        } catch {
            Issue.record("unexpected error on the next prediction: \(error)")
        }
        #expect(!next.isAlive)
        #expect(durations.values == [.seconds(30)])
        #expect(!gate.reattemptsEnded)
        await release.open()
        await stall.end()
    }

    @Test("a live gate's re-attempt load keeps its probe alive while the op runs")
    func liveGateProbeSeesLaunch() async throws {
        let started = Latch()
        let release = Latch()
        let timerRelease = Latch()
        let gate = CoreAICallGate(modelID: "model-live", bounds: bounds { _ in await timerRelease.wait() })
        let watch = ProbeWatch()
        let load = Task { try await gate.reattemptLoad("reload", watch.op(holding: release, started: started)) }
        await started.wait()
        #expect(watch.isAlive)
        await release.open()
        #expect(try await load.value == 2)
        #expect(gate.deadReason == nil)
        #expect(!gate.reattemptsEnded)
        await timerRelease.open()
    }
}
