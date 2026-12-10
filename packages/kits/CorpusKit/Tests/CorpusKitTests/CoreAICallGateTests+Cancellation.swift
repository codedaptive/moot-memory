// CoreAICallGateTests: cancellation tests. The suite and its traits are declared in CoreAICallGateTests.swift.

import Dispatch
import Foundation
import Testing
import CorpusKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

extension CoreAICallGateTests {
    @Test("a lookup's own cancellation is rethrown without killing the model")
    func lookupOperationCancellationLeavesModelLive() async {
        let gate = CoreAICallGate(modelID: "lookup-cancel", bounds: Self.bounds { _ in try await NeverTimer().wait() })
        #expect(!Task.isCancelled)
        await #expect(throws: CancellationError.self) {
            _ = try await gate.lookup("entrypoint") { () throws -> Int in throw CancellationError() }
        }
        #expect(gate.deadReason == nil)
    }

    @Test("a prediction's own cancellation is rethrown and kills the model")
    func runOperationCancellationKillsModel() async {
        let calls = CallCount()
        let gate = CoreAICallGate(modelID: "run-cancel", bounds: Self.bounds { _ in try await NeverTimer().wait() })
        #expect(!Task.isCancelled)
        await #expect(throws: CancellationError.self) {
            _ = try await gate.run("prediction") { () async throws -> Int in throw CancellationError() }
        }
        #expect(gate.deadReason != nil)
        do {
            _ = try await gate.run("next") { calls.add(); return 1 }
            Issue.record("expected a dead model")
        } catch EncoderError.modelDead {
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(calls.value == 0)
    }

    @Test("load and reattempt deadlines leave no dead model but end reattempts")
    func loadDeadlines() async {
        let first = AsyncStall()
        let firstDurations = DurationRecorder()
        do {
            _ = try await CoreAICallGate.load(asset: "asset-f", bound: .seconds(180), sleep: { duration in
                firstDurations.add(duration)
                await first.started.wait()
            }) { await first.wait(); return 1 }
            Issue.record("expected a load deadline")
        } catch let EncoderError.deadlineExceeded(text) {
            #expect(text.contains("asset-f"))
            #expect(text.contains("within 180.0 seconds"))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(firstDurations.values == [.seconds(180)])
        await first.end()

        let retry = AsyncStall()
        let retryDurations = DurationRecorder()
        let gate = CoreAICallGate(modelID: "model-f", bounds: Self.bounds(retryDurations) { _ in await retry.started.wait() })
        do {
            _ = try await gate.reattemptLoad("reload") { await retry.wait(); return 1 }
            Issue.record("expected a reattempt deadline")
        } catch let EncoderError.deadlineExceeded(text) {
            #expect(text.contains("model-f"))
            #expect(text.contains("reload"))
            #expect(text.contains("within 180.0 seconds"))
        } catch {
            Issue.record("unexpected error: \(error)")
        }
        #expect(retryDurations.values == [.seconds(180)])
        #expect(gate.reattemptsEnded)
        #expect(gate.deadReason == nil)
        await retry.end()
    }

    @Test("a completed prediction returns its value and keeps the model live")
    func runSuccess() async throws {
        let gate = CoreAICallGate(modelID: "model-g", bounds: Self.bounds { _ in try await NeverTimer().wait() })
        #expect(try await gate.run("prediction") { 73 } == 73)
        #expect(gate.deadReason == nil)
    }

    @Test("cancellation during or before a prediction leaves the model live")
    func cancellationLeavesModelLive() async {
        let stall = AsyncStall()
        let gate = CoreAICallGate(modelID: "model-h", bounds: Self.bounds { _ in try await NeverTimer().wait() })
        let running = Task { try await gate.run("prediction") { await stall.wait(); return 1 } }
        await stall.started.wait()
        running.cancel()
        await #expect(throws: CancellationError.self) { _ = try await running.value }
        #expect(gate.deadReason == nil)
        await stall.end()

        let ready = Latch()
        let proceed = Latch()
        let cancelled = Task {
            await ready.open()
            await proceed.wait()
            return try await gate.run("already cancelled") { 2 }
        }
        await ready.wait()
        cancelled.cancel()
        await proceed.open()
        await #expect(throws: CancellationError.self) { _ = try await cancelled.value }
        #expect(gate.deadReason == nil)
    }
}
