// Past 150 lines: the suite declaration and the load ladder's deadline, retry, wait-rule and fallback cases, eleven short tests; the re-attempt cases are in EngineLoadPolicyTests+Reattempt.swift.

import Foundation
import Testing
import CoreAI
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

@Suite("Neural Engine load policy", .scratchDirectory)
struct EngineLoadPolicyTests {

    @Test("a load deadline stops the ladder without retry or fallback")
    func deadlineStopsLoad() async {
        let log = AttemptLog()
        let deadline = EncoderError.deadlineExceeded("model load 180 seconds")
        await #expect(throws: deadline) {
            _ = try await policy(log).load(requesting: .neuralEngine) { attempt -> Int in
                await log.record(attempt)
                throw deadline
            }
        }
        #expect(await log.attempts == [.neuralEngine])
        #expect(await log.sleeps.isEmpty)
    }

    @Test("a reattempt deadline keeps the CPU without trying the GPU")
    func deadlineStopsReattempt() async {
        let log = AttemptLog()
        let deadline = EncoderError.deadlineExceeded("model load 180 seconds")
        let outcome = await policy(log).reattempt(from: .fallback(.cpu, reason: "busy"), deadReason: { nil }) { attempt -> Int in
            await log.record(attempt)
            throw deadline
        }
        guard case .stayed(let placement) = outcome else { Issue.record("expected to stay on CPU"); return }
        #expect(placement == .fallback(.cpu, reason: String(describing: deadline)))
        #expect(await log.attempts == [.neuralEngine])
        #expect(await log.sleeps.isEmpty)
    }

    @Test("deadline and dead errors cannot be classified by their payload text")
    func deadlineAndDeadAreNotRefusals() {
        for error in [EncoderError.deadlineExceeded("transient KernelError"), .modelDead("transient KernelError")] {
            #expect(!EngineLoadPolicy.isTransient(error))
            #expect(!EngineLoadPolicy.isRefusal(error))
        }
    }

    @Test("a transient refusal is retried and the engine load that follows is reported on the engine")
    func transientThenSuccess() async throws {
        let log = AttemptLog()
        let (value, placement) = try await policy(log).load(requesting: .neuralEngine) { attempt -> String in
            await log.record(attempt)
            if await log.attempts.count < 3 { throw TransientRefusal() }
            return "model"
        }
        #expect(value == "model" && placement == .neuralEngine)
        #expect(await log.attempts == [.neuralEngine, .neuralEngine, .neuralEngine])
        #expect(await log.sleeps == [.milliseconds(500), .milliseconds(1500)], "three tries over two seconds")
    }

    @Test("under the wait rule a refused engine ends the load; a broken asset still walks on")
    func waitRuleStopsAtTheEngine() async throws {
        let log = AttemptLog()
        let notes = NoteCount()
        var waiting = policy(log)
        waiting.refusalRule = .wait
        waiting.noteRefusal = { notes.add() }
        await #expect(throws: EncoderError.engineRefused(TransientRefusal().description)) {
            _ = try await waiting.load(requesting: .neuralEngine) { attempt -> Int in
                await log.record(attempt)
                throw TransientRefusal()
            }
        }
        // The engine's three tries, then no GPU attempt; the refusal is noted once.
        #expect(await log.attempts == [.neuralEngine, .neuralEngine, .neuralEngine])
        #expect(notes.value == 1)
        let brokenLog = AttemptLog()
        var brokenWaiting = policy(brokenLog)
        brokenWaiting.refusalRule = .wait
        brokenWaiting.refusedInProcess = { false }
        brokenWaiting.noteRefusal = { notes.add() }
        let (_, placement) = try await brokenWaiting.load(requesting: .neuralEngine) { attempt -> Int in
            await brokenLog.record(attempt)
            if attempt == .neuralEngine { throw BrokenAsset() }
            return 1
        }
        #expect(placement == .fallback(.gpu, reason: "malformed asset"))
        #expect(notes.value == 1, "a broken asset is no refusal")
        // A refused engine re-attempt under the rule is noted too.
        var refusedAgain = policy(AttemptLog())
        refusedAgain.refusalRule = .wait
        refusedAgain.noteRefusal = { notes.add() }
        _ = await refusedAgain.reattempt(from: .fallback(.gpu, reason: "busy"), deadReason: { nil }) { _ -> Int in throw TransientRefusal() }
        #expect(notes.value == 2)
        #expect(EngineLoadPolicy.isRefusal(EncoderError.engineRefused("x")) && EngineLoadPolicy.isRefusal(TransientRefusal()))
        #expect(!EngineLoadPolicy.isRefusal(BrokenAsset()))
        #expect(ModelProcessPolicy.isEngineRefusal(ModelEngineRefusal(model: "m", reason: "busy")))
        // After a refusal anywhere in the process, a GPU rung is refused too: no GPU load follows one.
        let barredLog = AttemptLog()
        var barred = policy(barredLog)
        barred.refusalRule = .wait
        barred.refusedInProcess = { true }
        await #expect(throws: EncoderError.engineRefused(ModelProcessPolicy.gpuLoadBarredReason)) {
            _ = try await barred.load(requesting: .gpu) { attempt -> Int in
                await barredLog.record(attempt)
                return 1
            }
        }
        #expect(await barredLog.attempts.isEmpty)
        // Both the process default and the live policy use the fallBack refusal rule.
        #expect(ModelProcessPolicy.engineRefusalRule == .fallBack && EngineLoadPolicy.live.refusalRule == .fallBack)
    }

    @Test("GPU only: one GPU attempt, no engine attempt, and the reason names the switch")
    func gpuOnlySkipsTheEngine() async throws {
        let log = AttemptLog()
        var gpu = policy(log)
        gpu.gpuOnly = true
        let (value, placement) = try await gpu.load(requesting: .neuralEngine) { attempt -> String in
            await log.record(attempt)
            return "gpu model"
        }
        #expect(value == "gpu model")
        #expect(placement == .fallback(.gpu, reason: "MOOTX01_ENCODER_UNIT=gpu"))
        #expect(await log.attempts == [.gpu])
        #expect(await log.sleeps.isEmpty)
    }

    @Test("an engine that stays refused falls back to the GPU and says why")
    func persistentRefusalFallsBack() async throws {
        let log = AttemptLog()
        let (value, placement) = try await policy(log).load(requesting: .neuralEngine) { attempt -> String in
            await log.record(attempt)
            if attempt == .neuralEngine { throw TransientRefusal() }
            return "gpu model"
        }
        #expect(value == "gpu model")
        #expect(placement.unit == .gpu)
        #expect(placement.fallbackReason?.contains("transient") == true)
        #expect(placement.description.hasPrefix("gpu (fallback: Error Domain=com.apple.appleneuralengine Code=54"))
        #expect(await log.attempts == [.neuralEngine, .neuralEngine, .neuralEngine, .gpu])
    }

    @Test("an error that is not transient is not retried: one engine attempt, then the fallback")
    func nonTransientFallsBackAtOnce() async throws {
        let log = AttemptLog()
        let (_, placement) = try await policy(log).load(requesting: .neuralEngine) { attempt -> Int in
            await log.record(attempt)
            if attempt == .neuralEngine { throw BrokenAsset() }
            return 1
        }
        #expect(placement == .fallback(.gpu, reason: "malformed asset"))
        let attempts = await log.attempts
        let sleeps = await log.sleeps
        #expect(attempts == [.neuralEngine, .gpu] && sleeps.isEmpty)
    }

    @Test("GPU only with the GPU refused: no engine attempt, the CPU loads, the reason names the switch")
    func gpuOnlyRefusedFallsToCPU() async throws {
        let log = AttemptLog()
        var gpu = policy(log)
        gpu.gpuOnly = true
        let (_, placement) = try await gpu.load(requesting: .neuralEngine) { attempt -> Int in
            await log.record(attempt)
            if attempt == .gpu { throw GPURefusal() }
            return 1
        }
        #expect(placement == .fallback(.cpu, reason: "MOOTX01_ENCODER_UNIT=gpu"))
        #expect(await log.attempts == [.gpu, .cpu])
    }

    @Test("transient is matched on the word, in the description or the NSError text")
    func transientMatch() {
        #expect(EngineLoadPolicy.isTransient(TransientRefusal()))
        #expect(EngineLoadPolicy.isTransient(
            NSError(domain: "x", code: 1, userInfo: [NSLocalizedDescriptionKey: "busy (Transient)"])))
        #expect(!EngineLoadPolicy.isTransient(BrokenAsset()))
    }

    @Test("the placement prints neural-engine, gpu or cpu, with the reason after a fallback")
    func placementText() {
        #expect(ComputePlacement.neuralEngine.description == "neural-engine")
        #expect(ComputePlacement.fallback(.gpu, reason: "busy").description == "gpu (fallback: busy)")
        #expect(ComputePlacement.on(.cpu).description == "cpu")
        #expect(ComputePlacement.fallback(.cpu, reason: "no GPU").description == "cpu (fallback: no GPU)")
        // The setting's spelling is the wire vocabulary.
        #expect(ComputePlacement.Unit(rawValue: "neural-engine") == .neuralEngine)
        #expect(ComputePlacement.Unit(rawValue: "neural_engine") == nil)
    }
}
