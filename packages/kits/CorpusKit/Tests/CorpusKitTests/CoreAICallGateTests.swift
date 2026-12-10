import Dispatch
import Foundation
import Testing
import CorpusKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

@Suite("Core AI call gate")
struct CoreAICallGateTests {
    @Test("a stuck prediction ends at its deadline")
    func runDeadline() async {
        let stall = AsyncStall()
        let durations = DurationRecorder()
        let gate = CoreAICallGate(modelID: "model-a", bounds: Self.bounds(durations) { _ in await stall.started.wait() })
        do {
            _ = try await gate.run("prediction") { await stall.wait(); return 1 }
            Issue.record("expected a deadline")
        } catch let EncoderError.deadlineExceeded(text) {
            #expect(text.contains("model-a"))
            #expect(text.contains("prediction"))
            #expect(text.contains("within 30.0 seconds"))
            #expect(!text.localizedCaseInsensitiveContains("transient"))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(durations.values == [.seconds(30)])
        await stall.end()
    }

    @Test("a dead gate calls neither the next prediction nor its timer")
    func deadGateSkipsRunAndTimer() async {
        let stall = AsyncStall()
        let timers = CallCount()
        let calls = CallCount()
        let durations = DurationRecorder()
        let gate = CoreAICallGate(modelID: "model-b", bounds: Self.bounds(durations) { _ in
            timers.add()
            await stall.started.wait()
        })
        await #expect(throws: EncoderError.self) {
            _ = try await gate.run("prediction") { await stall.wait(); return 1 }
        }
        do {
            _ = try await gate.run("next") { calls.add(); return 2 }
            Issue.record("expected a dead model")
        } catch let EncoderError.modelDead(text) {
            #expect(text.contains("model-b"))
            #expect(text.contains("prediction"))
            #expect(text.contains("within 30.0 seconds"))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(calls.value == 0)
        #expect(timers.value == 1)
        #expect(durations.values == [.seconds(30)])
        await stall.end()
    }

    @Test("a runtime error is rethrown once and the dead reason hides its text")
    func runtimeErrorKillsModel() async {
        let timer = NeverTimer()
        let calls = CallCount()
        let gate = CoreAICallGate(modelID: "model-c", bounds: Self.bounds { _ in try await timer.wait() })
        do {
            _ = try await gate.run("prediction") { () async throws -> Int in throw RuntimeFault(marker: 73) }
            Issue.record("expected the original runtime error")
        } catch let error as RuntimeFault {
            #expect(error == RuntimeFault(marker: 73))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        do {
            _ = try await gate.run("prediction") { calls.add(); return 1 }
            Issue.record("expected a dead model")
        } catch let error as EncoderError {
            guard case .modelDead(let text) = error else { Issue.record("expected modelDead"); return }
            #expect(text.contains("model-c"))
            #expect(text.contains("prediction"))
            #expect(!text.contains("transient"))
            #expect(!text.contains("KernelError"))
            #expect(!EngineLoadPolicy.isTransient(error))
            #expect(!EngineLoadPolicy.isRefusal(error))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(calls.value == 0)
    }

    @Test("a blocked lookup leaves the caller actor free and kills the gate at the deadline")
    func lookupDoesNotBlockActor() async {
        let stall = SyncStall()
        let fire = Latch()
        let completed = CallCount()
        let durations = DurationRecorder()
        let gate = CoreAICallGate(modelID: "model-d", bounds: Self.bounds(durations) { _ in await fire.wait() })
        let caller = LookupCaller(gate: gate)
        let lookup = Task {
            do {
                _ = try await caller.lookup(stall)
                Issue.record("expected a deadline")
            } catch let EncoderError.deadlineExceeded(text) {
                #expect(text.contains("model-d"))
                #expect(text.contains("entrypoint"))
                #expect(text.contains("within 45.0 seconds"))
            } catch {
                Issue.record("unexpected error: \(error)")
            }
            completed.add()
        }
        await stall.waitFor(stall.started)
        #expect(await caller.otherCall() == 42)
        #expect(completed.value == 0)
        await fire.open()
        await lookup.value
        #expect(durations.values == [.seconds(45)])
        #expect(gate.deadReason != nil)
        stall.release.signal()
        await stall.waitFor(stall.finished)
    }

    @Test("a lookup error is rethrown unchanged without killing the model")
    func lookupErrorLeavesModelLive() async {
        let timer = NeverTimer()
        let gate = CoreAICallGate(modelID: "model-e", bounds: Self.bounds { _ in try await timer.wait() })
        do {
            _ = try await gate.lookup("entrypoint") { () throws -> Int in throw LookupFault(marker: 91) }
            Issue.record("expected the original lookup error")
        } catch let error as LookupFault {
            #expect(error == LookupFault(marker: 91))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(gate.deadReason == nil)
    }

}
