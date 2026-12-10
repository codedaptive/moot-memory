// The integration group's Core AI compute ladder test: it loads through the engine guard
// against real temporary files.
#if os(macOS) && canImport(CoreAI)
import CoreAI
import CorpusKitProviders
import FactExtractionKit
import FactExtractionKitTestSupport
import Foundation
import ModelRuntimeKit
import ModelRuntimeKitProviders
import Testing
@testable import FactExtractionKitProviders

/// A persistent purge retries the engine, then falls back without recording a refusal, given a readable process
/// log that shows none. Swift only: the Rust port has no Neural Engine rung (candle's GPU and CPU,
/// FACTEXTRACTIONKIT_SPEC § The compute ladder), so it has no purge to recover.
@Test("a persistent purged specialization retries the engine and loads on the GPU under wait")
func aPersistentPurgeLoadsOnTheGPU() async throws {
    // asset() has no main.hash, so the guard's clear touches no cache.
    let url = try asset()
    defer { try? FileManager.default.removeItem(at: url.deletingLastPathComponent()) }
    let reads = Reads(), placements = ModelPlacements()
    CoreAIModelLoad.engineGuard = CorpusEngineCompileGuard()
    let purge = NSError(domain: "Foundation._GenericObjCError", code: 0)
    var calls = 0, notes = 0
    let value = try await CoreAIEngineGuard.$logReader.withValue(reads.reader([])) {
        try await CoreAIModelLoad.load(url, name: "member", preferring: .neuralEngine, recordingIn: placements,
                                       rule: .wait, gpuFirst: [], refusedInProcess: { false },
                                       noteRefusal: { notes += 1 }) { options -> String in
            calls += 1
            #expect(options.preferredComputeUnitKind == (calls <= 2 ? .neuralEngine : .gpu))
            if calls <= 2 { throw purge }
            return "the GPU rung's program"
        }
    }
    #expect(calls == 3 && value == "the GPU rung's program")
    #expect(notes == 0 && reads.count == 1)
    let placement = try #require(placements.all().first)
    #expect(placement.requestedUnit == .neuralEngine && placement.unit == .gpu && placement.fellBack)
    #expect(placements.all() == [ModelPlacement(model: "member", requestedUnit: .neuralEngine, unit: .gpu,
        fallbackReason: "neural-engine: " + ModelComputeLadder.reason(purge))])
}
#endif
