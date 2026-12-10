#if os(macOS) && canImport(CoreAI)
import FactExtractionKit
import Foundation
import ModelRuntimeKit
import Testing
@testable import FactExtractionKitProviders

/// The Tiny extractor's operation over a `ModelHost` whose engine is a
/// scripted stand-in, held where the operation's own engine would be.
@Suite struct TinyExtractionOperationTests {
    private static func configuration() throws -> CoreAINuExtractWorkerConfiguration {
        try CoreAINuExtractWorkerConfiguration(assetURL: URL(fileURLWithPath: "/tiny.aimodel"),
            tokenizerURL: URL(fileURLWithPath: "/tokenizer.json"), modelVersion: "v", prefillTokens: 64)
    }
    private static let spec = FactExtractorModelSpec(providerID: "scripted", modelID: "m", modelVersion: "v",
        schemaVersion: "kgfact-extraction-v1", extractorKind: .specializedModel, maximumInputCharacters: 100,
        maximumFactsPerSource: 4)

    /// A host holding a stand-in engine that answers `run`, with `placements`
    /// as the record its load wrote.
    private static func host(placements: ModelPlacements = ModelPlacements(),
                             run: @escaping @Sendable (FactExtractionRequest) async throws -> FactExtractionResponse)
        async throws -> ModelHost {
        let host = ModelHost(loaders: ModelHostLoaders())
        _ = try await host.hostedModel(TinyExtractionOperation.model) {
            TinyHostedEngine(extractor: CoreAINuExtractInlineFactExtractor(spec: spec, run: run), placements: placements)
        }
        return host
    }

    private static func extraction(_ id: UInt64) throws -> MootAIProtocol.Request {
        .init(protocolVersion: 6, requestID: id, extraction: try MootAIPayload(encoding: FactExtractionRequest(
            sourceID: "s", sourceDigest: "d", sourceText: "Ada", eligibleSourceSpans: [], maximumFacts: 2)))
    }

    private static func answer(_ request: MootAIProtocol.Request, _ host: ModelHost) async throws
        -> MootAIProtocol.Response {
        await TinyExtractionOperation.operation(extractor: try configuration()).answer(request, host)
    }

    @Test("with no extractor a request is refused modelOff and the model is off")
    func noExtractorIsModelOff() async throws {
        let host = ModelHost(loaders: ModelHostLoaders())
        let response = await TinyExtractionOperation.operation(extractor: nil).answer(try Self.extraction(1), host)
        #expect(response.error == "mootai hosts no NuExtract engine" && response.errorCode == "modelOff")
        #expect(await host.loadStates().map(\.state) == [.off])
    }

    @Test("an extraction is answered with the engine's result, and its load's placement is the host's, once")
    func extractionCarriesThePlacement() async throws {
        let placements = ModelPlacements()
        let host = try await Self.host(placements: placements) { request in
            FactExtractionResponse(sourceDigest: request.sourceDigest, providerID: "scripted", modelID: "m",
                                   modelVersion: "v", schemaVersion: "kgfact-extraction-v1", candidates: [])
        }
        let placement = ModelPlacement(model: "tiny", requestedUnit: .gpu, unit: .cpu, fallbackReason: "gpu: no device")
        placements.record(placement)
        let response = try await Self.answer(try Self.extraction(7), host)
        #expect(response.requestID == 7 && response.error == nil)
        #expect(try response.result?.decode(FactExtractionResponse.self).sourceDigest == "d")
        #expect(await host.loadStates() == [ModelLoadStatus(model: "nuextract", state: .runningLower, unit: .cpu,
                                                             reason: "gpu: no device")])
        #expect(ModelPlacements.shared.all().contains(placement))
        #expect(placements.takeUnsent().isEmpty)
    }

    @Test("an engine refusal leaves the model waiting")
    func anEngineRefusalWaits() async throws {
        let host = try await Self.host { _ in throw ModelEngineRefusal(model: "tiny", reason: "no ANE resources") }
        let response = try await Self.answer(try Self.extraction(2), host)
        #expect(response.error != nil)
        #expect(await host.loadStates().map(\.state) == [.waiting])
    }

    @Test("a shaped prompt with a zero bound, or a payload that is no request, is refused as invalid",
          arguments: [#"{"prompt":"p","maximumInputTokens":64,"maximumChunks":0,"maximumFacts":4}"#,
                      #"{"prompt":"","maximumInputTokens":64,"maximumChunks":1,"maximumFacts":4}"#,
                      #"{"prompt":"p"}"#])
    func malformedShapedPromptsAreInvalid(_ payload: String) async throws {
        let host = try await Self.host { _ in throw FactExtractionError.inferenceFailed("not reached") }
        let shaped = try JSONDecoder().decode(MootAIPayload.self, from: Data(payload.utf8))
        let response = try await Self.answer(.init(protocolVersion: 6, requestID: 3, shapedPrompt: shaped), host)
        #expect(response.errorCode == "invalidRequest")
    }

    @Test("an engine failure keeps its code")
    func anEngineFailureKeepsItsCode() async throws {
        let host = try await Self.host { _ in throw FactExtractionError.needsSubdivision("long") }
        #expect(try await Self.answer(try Self.extraction(4), host).errorCode == "needsSubdivision")
    }
}
#endif
