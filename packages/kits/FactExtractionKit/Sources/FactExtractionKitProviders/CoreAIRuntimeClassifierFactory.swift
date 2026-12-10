import FactExtractionKit
import Foundation
import ModelRuntimeKit

#if os(macOS) && canImport(CoreAI)
import CoreAI
import ModelRuntimeKitProviders

/// A GLiClass finder member's Core AI checkpoint with label tokens supplied
/// afresh for each request. The loaded functions are shareable; label buffers
/// are not. The descriptor must list the member's `member_manifest.json`,
/// whose label capacity, sequence length and temperature the fp16 engine graph
/// runs at, and may list its `config.json`, whose scorer must not be
/// cross-attention (`GliclassScorerCheck`). `computeUnit` is the unit the
/// asset prefers, nil meaning `preferredUnit`; the load walks the compute
/// ladder down from it (`CoreAIModelLoad`), a refused unit recorded and the
/// next loaded. Placement is the load path; a stack sample is the proof.
public struct CoreAIRuntimeClassifierFactory: ModelRuntimeBackendFactory {
    /// The unit a member's engine graph prefers unless the factory names one.
    static let preferredUnit: FactComputeUnit = .neuralEngine

    public let modelURL: URL
    public let tokenizerURL: URL
    public let computeUnit: FactComputeUnit?
    public init(modelURL: URL, tokenizerURL: URL, computeUnit: FactComputeUnit? = nil) {
        self.modelURL = modelURL; self.tokenizerURL = tokenizerURL; self.computeUnit = computeUnit
    }

    /// - Throws: `RuntimeFailure.unsupportedPackage` for a package that is not
    ///   a GLiClass classification package, lists no valid member manifest
    ///   (`GliclassRuntimeShape.forPackage`) or names a cross-attention
    ///   scorer; `assetMismatch` when a file the load reads is not listed; the
    ///   load's failures.
    public func load(descriptor: ModelPackageDescriptor) async throws -> any ModelRuntimeBackend {
        guard descriptor.supportedTaskKinds.contains("classification"),
              descriptor.architecture == "gliclass-coreai",
              let member = descriptor.assets.first(where: { $0.name == GliclassMemberManifest.fileName }) else {
            throw RuntimeFailure.unsupportedPackage
        }
        let config = GliclassScorerCheck.config(descriptor)
        // The shape and the scorer are read from these files, so they must be ones the manager hashed.
        let roots = [modelURL, tokenizerURL, URL(fileURLWithPath: member.path)] + (config.map { [$0] } ?? [])
        do {
            try descriptor.validateAssetCoverage(roots: roots)
        } catch let failure as RuntimeFailure {
            throw failure
        } catch {
            throw RuntimeFailure.assetMismatch
        }
        let shape = try GliclassRuntimeShape.forPackage(descriptor, runtime: "gliclass-coreai")
        if let config { try GliclassScorerCheck.check(config: config) }
        return GliclassRuntimeBackend(encoder: try GliclassPromptEncoder(tokenizerURL: tokenizerURL), shape: shape,
            scorer: try await CoreAIGliclassWindowScorer(modelURL: modelURL, shape: shape,
                unit: (computeUnit ?? Self.preferredUnit).modelComputeUnit))
    }
}

/// Scores windows on a finder member's fp16 engine graph: `embed_l<L>` (Int32
/// `input_ids` and `segment_ids` -> fp16 `embeddings`; the 50,371-token
/// vocabulary exceeds Int16, so this lookup runs off the engine) then
/// `encode_l<L>` (those embeddings, a Float16 `attention_mask` and an fp16
/// `label_pool` -> fp16 `logits` padded to a multiple of 32, `EngineOutput`).
private actor CoreAIGliclassWindowScorer: GliclassWindowScorer {
    private var model: AIModel?
    private var functions: (embed: InferenceFunction, encode: InferenceFunction)?
    private let shape: GliclassRuntimeShape
    init(modelURL: URL, shape: GliclassRuntimeShape, unit: ModelComputeUnit) async throws {
        self.shape = shape
        let loaded = try await CoreAIModelLoad.model(contentsOf: modelURL, preferring: unit,
            name: "gliclass finder member \(modelURL.deletingLastPathComponent().lastPathComponent)")
        guard let embed = try loaded.loadFunction(named: "embed_l\(shape.sequenceLength)"),
              let encode = try loaded.loadFunction(named: "encode_l\(shape.sequenceLength)") else {
            throw RuntimeFailure.unavailableBackend
        }
        functions = (embed, encode)
        model = loaded
    }
    func logits(for window: GliclassWindow) async throws -> [Float] {
        guard let functions else { throw RuntimeFailure.unavailableBackend }
        let inputs = try GliclassWindowInputs(window: window, shape: shape)
        let length = shape.sequenceLength, capacity = shape.labelCapacity
        await CoreAIExecutionGate.shared.acquire()
        defer { CoreAIExecutionGate.shared.release() }
        var embedded = try await functions.embed.run(inputs: [
            "input_ids": NDArray(scalars: inputs.ids, shape: [1, length]),
            "segment_ids": NDArray(scalars: inputs.segments, shape: [1, length])])
        guard let embeddings = embedded.remove("embeddings")?.ndArray else { throw RuntimeFailure.inferenceFailed }
        var encoded = try await functions.encode.run(inputs: [
            "embeddings": embeddings,
            "attention_mask": NDArray(scalars: EngineOutput.mask(real: inputs.realTokens, length: length), shape: [1, length]),
            "label_pool": NDArray(scalars: inputs.pool.map(Float16.init), shape: [1, capacity, length])])
        guard let logits = encoded.remove("logits")?.ndArray else { throw RuntimeFailure.inferenceFailed }
        return Array(try EngineOutput.leading(logits, count: capacity).prefix(window.labelSpans.count))
    }
    func unload() async { functions = nil; model = nil }
}
#endif
