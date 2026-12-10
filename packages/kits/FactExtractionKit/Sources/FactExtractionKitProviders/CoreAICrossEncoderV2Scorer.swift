#if os(macOS) && canImport(CoreAI)
import CoreAI
import FactExtractionKit
import Foundation
import ModelRuntimeKitProviders

/// The Core AI form of a `cross-encoder-judge-v2` package's `model` asset:
/// for every rung R, `embed_l<R>` (`input_ids` int32 [1, R] → `embeddings`
/// float16 [1, R, H]) and `encode_l<R>` (`embeddings`, `attention_mask`
/// float16 [1, R] → `scores` float16 [1, scores_columns]), H read from the
/// asset. A pair runs on the rung its padded length names; P(true) is the
/// host softmax of its scores (`CrossEncoderJudgeMath.probability`). The asset
/// is asked for on the compute ladder as `cross-encoder judge`, preferring the
/// manifest's start chip (`FactJudgeStartChip`), and compiles once, on the
/// first call (a failed load is kept, `BonsaiModelLoad`).
///
/// No unit test of its own: it needs Core AI and a real asset. It is exercised
/// by `realPackage(env:fixture:pin:)` in
/// `Tests/Integration/FactExtractionKitIntegrationTests/CrossEncoderJudgeV2IntegrationTests.swift`
/// (integration group), which returns early, covering nothing, unless
/// `MOOT_CROSS_ENCODER_JUDGE_V23_COREAI` or `MOOT_CROSS_ENCODER_JUDGE_V30_COREAI`
/// names a package; its softmax is unit-tested in `CrossEncoderJudgeMathTests.swift`.
struct CoreAICrossEncoderV2Scorer: CrossEncoderPairScorer {
    private struct Rung: Sendable {
        let embed: InferenceFunction
        let encode: InferenceFunction
        let mask: NDArrayDescriptor
    }
    private struct Loaded: Sendable {
        let model: AIModel
        let rungs: [Int: Rung]
    }
    private let fields: CrossEncoderV2Manifest
    private let load: BonsaiModelLoad<Loaded>

    /// A scorer over the asset at `asset`, built for the package's `fields`,
    /// its load preferring `unit`.
    init(asset: URL, fields: CrossEncoderV2Manifest, preferring unit: FactComputeUnit) {
        self.fields = fields
        load = BonsaiModelLoad {
            let model = try await CoreAIModelLoad.model(contentsOf: asset, preferring: unit.modelComputeUnit,
                                                         name: "cross-encoder judge")
            var rungs: [Int: Rung] = [:]
            for length in fields.rungs { rungs[length] = try Self.rung(model, length: length, scoresColumns: fields.scoresColumns) }
            return Loaded(model: model, rungs: rungs)
        }
    }

    /// `model`'s two functions at `length`, checked against the signature above.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` for a missing function
    ///   or any other signature.
    private static func rung(_ model: AIModel, length: Int, scoresColumns: Int) throws -> Rung {
        guard let embed = try model.loadFunction(named: "embed_l\(length)"),
              let encode = try model.loadFunction(named: "encode_l\(length)"),
              Set(embed.descriptor.inputNames) == ["input_ids"],
              Set(encode.descriptor.inputNames) == ["embeddings", "attention_mask"],
              case .ndArray(let ids)? = embed.descriptor.inputDescriptor(of: "input_ids"),
              ids.shape == [1, length], ids.scalarType == .int32,
              case .ndArray(let embedded)? = embed.descriptor.outputDescriptor(of: "embeddings"),
              embedded.shape.count == 3, embedded.shape[0] == 1, embedded.shape[1] == length, embedded.shape[2] > 0,
              embedded.scalarType == .float16,
              case .ndArray(let embeddings)? = encode.descriptor.inputDescriptor(of: "embeddings"), embeddings == embedded,
              case .ndArray(let mask)? = encode.descriptor.inputDescriptor(of: "attention_mask"),
              mask.shape == [1, length], mask.scalarType == .float16,
              case .ndArray(let scores)? = encode.descriptor.outputDescriptor(of: "scores"),
              scores.shape == [1, scoresColumns], scores.scalarType == .float16 else {
            throw FactExtractionError.invalidRequest("cross-encoder judge asset is not embed_l<R> input_ids -> embeddings, "
                + "encode_l<R> embeddings, attention_mask -> scores for each rung")
        }
        return Rung(embed: embed, encode: encode, mask: mask)
    }

    /// The asset's P(true) for one pair padded to a rung.
    ///
    /// - Throws: the load's errors; `FactExtractionError.inferenceFailed` when
    ///   the pair's length is not a rung, an output is missing or `scores` is
    ///   not `scores_columns` float16 values; `CrossEncoderJudgeMath.probability`'s.
    func pTrue(inputIDs: [Int32], attentionMask: [Float]) async throws -> Double {
        let loaded = try await load.value()
        guard let rung = loaded.rungs[inputIDs.count] else {
            throw FactExtractionError.inferenceFailed("cross-encoder judge pair length is not a rung")
        }
        var mask = NDArray(descriptor: rung.mask)
        let view = mask.mutableView(as: Float16.self)
        view.withUnsafeMutablePointer { pointer, _, strides in
            for (column, value) in attentionMask.enumerated() { pointer[column * strides[1]] = Float16(value) }
        }
        let ids = NDArray(scalars: inputIDs, shape: [1, inputIDs.count])
        await CoreAIExecutionGate.shared.acquire()
        defer { CoreAIExecutionGate.shared.release() }
        var embedded = try await rung.embed.run(inputs: ["input_ids": ids])
        guard let embeddings = embedded.remove("embeddings")?.ndArray else {
            throw FactExtractionError.inferenceFailed("cross-encoder judge embed returned no embeddings")
        }
        var encoded = try await rung.encode.run(inputs: ["embeddings": embeddings, "attention_mask": mask])
        guard let array = encoded.remove("scores")?.ndArray, array.scalarType == .float16,
              let values = array.view(as: Float16.self).contiguousElements, values.count == fields.scoresColumns else {
            throw FactExtractionError.inferenceFailed("cross-encoder judge output is not scores_columns scores")
        }
        let scores = (0..<values.count).map { Double(values[$0]) }
        return try CrossEncoderJudgeMath.probability(scores: scores, labels: fields.labels, supportIndex: fields.supportIndex)
    }
}
#endif
