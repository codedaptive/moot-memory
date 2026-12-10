// EngineLoadPolicyTests: reattempt tests. The suite and its traits are declared in EngineLoadPolicyTests.swift.
// Past 150 lines: the engine re-attempt and CPU fallback cases of the load ladder, ten tests on the suite's fake encoders.

import Foundation
import Testing
import CoreAI
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

extension EngineLoadPolicyTests {
    @Test("GPU only also stops the engine re-attempt")
    func gpuOnlyStopsTheReattempt() {
        var policy = policy(AttemptLog())
        policy.gpuOnly = true
        let gpu = ComputePlacement.fallback(.gpu, reason: "MOOTX01_ENCODER_UNIT=gpu")
        #expect(!policy.reattemptDue(requested: .neuralEngine, placement: gpu, last: nil, now: ContinuousClock.now))
    }

    @Test("a re-attempt from the GPU that the engine now accepts goes back to the engine")
    func reattemptReturnsToTheEngine() async {
        let log = AttemptLog()
        let outcome = await policy(log).reattempt(from: .fallback(.gpu, reason: "busy"), deadReason: { nil }) { attempt -> String in
            await log.record(attempt)
            return "engine model"
        }
        guard case .moved(let value, let placement) = outcome else { Issue.record("expected a move"); return }
        #expect(value == "engine model" && placement == .neuralEngine)
        #expect(await log.attempts == [.neuralEngine])
    }

    @Test("a re-attempt the engine refuses again keeps the GPU and updates the reason")
    func reattemptRefusedStaysOnTheGPU() async {
        let log = AttemptLog()
        let outcome = await policy(log).reattempt(from: .fallback(.gpu, reason: "busy"), deadReason: { nil }) { attempt -> String in
            await log.record(attempt)
            throw BrokenAsset()
        }
        guard case .stayed(let placement) = outcome else { Issue.record("expected to stay"); return }
        #expect(placement == .fallback(.gpu, reason: "malformed asset"))
        #expect(await log.attempts == [.neuralEngine], "the GPU model is already loaded; it is not loaded again")
    }

    @Test(
        "a re-attempt from the CPU takes the engine, else stays on the CPU with the engine's reason; under the wait rule a refusal is noted; no GPU attempt",
        arguments: CPUReattempt.allCases)
    func reattemptFromTheCPU(engine: CPUReattempt) async {
        let log = AttemptLog()
        let notes = NoteCount()
        var reattempting = policy(log)
        if engine == .refusedUnderWait {
            reattempting.refusalRule = .wait
            reattempting.noteRefusal = { notes.add() }
        }
        let outcome = await reattempting.reattempt(from: .fallback(.cpu, reason: "busy"), deadReason: { nil }) { attempt -> Int in
            await log.record(attempt)
            switch engine {
            case .accepts: return 1
            case .broken: throw BrokenAsset()
            case .refusedUnderWait: throw EncoderError.engineRefused("engine refused")
            }
        }
        #expect(await log.attempts == [.neuralEngine])
        switch engine {
        case .accepts:
            guard case .moved(let value, let placement) = outcome else { Issue.record("expected a move to the engine"); return }
            #expect(value == 1)
            #expect(placement == .neuralEngine)
        case .broken:
            guard case .stayed(let placement) = outcome else { Issue.record("expected to stay on the CPU"); return }
            #expect(placement == .fallback(.cpu, reason: "malformed asset"))
        case .refusedUnderWait:
            guard case .stayed(let placement) = outcome else { Issue.record("expected to stay on the CPU"); return }
            #expect(placement == .fallback(.cpu, reason: "engineRefused(\"engine refused\")"))
            #expect(notes.value == 1)
        }
    }

    @Test("when every unit refuses, the last error is thrown after the engine, the GPU and the CPU were tried")
    func fallbackFailureThrows() async {
        let log = AttemptLog()
        await #expect(throws: BrokenAsset.self) {
            _ = try await policy(log).load(requesting: .neuralEngine) { attempt -> Int in
                await log.record(attempt); throw BrokenAsset()
            }
        }
        #expect(await log.attempts == [.neuralEngine, .gpu, .cpu])
    }

    @Test("a GPU that refuses after the engine refused falls back to the CPU, with the engine's reason")
    func engineThenGPURefusedFallsBackToCPU() async throws {
        let log = AttemptLog()
        let (_, placement) = try await policy(log).load(requesting: .neuralEngine) { attempt -> Int in
            await log.record(attempt)
            if attempt != .cpu { throw BrokenAsset() }
            return 1
        }
        #expect(placement == .fallback(.cpu, reason: "malformed asset"))
        #expect(await log.attempts == [.neuralEngine, .gpu, .cpu])
    }

    @Test("a GPU request loads on the GPU with no engine attempt and no retry, and reports no fallback")
    func gpuRequestSkipsTheEngine() async throws {
        let log = AttemptLog()
        let (_, placement) = try await policy(log).load(requesting: .gpu) { attempt -> Int in
            await log.record(attempt); return 1
        }
        #expect(placement == .on(.gpu) && placement.description == "gpu")
        #expect(await log.attempts == [.gpu])
        #expect(await log.sleeps.isEmpty)
    }

    @Test("a refused GPU request falls back to the CPU and says why")
    func gpuRequestFallsBackToCPU() async throws {
        let log = AttemptLog()
        let (_, placement) = try await policy(log).load(requesting: .gpu) { attempt -> Int in
            await log.record(attempt)
            if attempt == .gpu { throw BrokenAsset() }
            return 1
        }
        #expect(placement == .fallback(.cpu, reason: "malformed asset"))
        #expect(placement.description == "cpu (fallback: malformed asset)")
        #expect(await log.attempts == [.gpu, .cpu])
    }

    @Test("a CPU request is the last unit: one attempt, and its refusal is thrown")
    func cpuRequestIsTheLastUnit() async throws {
        let log = AttemptLog()
        let (_, placement) = try await policy(log).load(requesting: .cpu) { attempt -> Int in
            await log.record(attempt); return 1
        }
        #expect(placement == .on(.cpu) && placement.description == "cpu")
        await #expect(throws: BrokenAsset.self) {
            _ = try await policy(log).load(requesting: .cpu) { attempt -> Int in
                await log.record(attempt); throw BrokenAsset()
            }
        }
        #expect(await log.attempts == [.cpu, .cpu])
    }

    @Test("only an encoder that asked for the engine re-attempts it, at most once per interval")
    func reattemptOnlyWhenTheEngineWasRequested() {
        let policy = policy(AttemptLog())
        let now = ContinuousClock.now
        let off = ComputePlacement.fallback(.gpu, reason: "busy")
        #expect(policy.reattemptDue(requested: .neuralEngine, placement: off, last: nil, now: now))
        #expect(!policy.reattemptDue(requested: .neuralEngine, placement: .neuralEngine, last: nil, now: now))
        #expect(!policy.reattemptDue(requested: .neuralEngine, placement: off, last: now - .seconds(30), now: now))
        #expect(policy.reattemptDue(requested: .neuralEngine, placement: off, last: now - .seconds(60), now: now))
        // An operator's GPU or CPU choice is never pulled back to the engine.
        #expect(!policy.reattemptDue(requested: .gpu, placement: .on(.gpu), last: nil, now: now))
        #expect(!policy.reattemptDue(requested: .gpu, placement: .fallback(.cpu, reason: "x"), last: nil, now: now))
        #expect(!policy.reattemptDue(requested: .cpu, placement: .on(.cpu), last: nil, now: now))
    }
}
