// CoreAIPairInference.swift
//
// The cross encoder's pair-logit seam on the Core AI framework (ADR-029 D2).
// Loads the `<artifact>.aimodel` the bundling unit places beside `vocab.txt`
// through `CoreAIEntrypointModel` (the Neural Engine load policy) and scores
// ONE chunk of pairs per inference: Int16 `input_ids` and `token_type_ids`
// and a Float16 `attention_mask` of shape `[B, L]`, the smallest
// `InferenceShape` of the asset's ladder that holds the chunk, on the
// asset's entrypoint for that shape (`r<B>_l<L>`). It reads the fp16
// `logits` output of shape `[B]` as `Float`, dropping the padded rows. The
// pairs are sorted by token count and cut into chunks by the ladder's plan,
// and every logit is written back to its span's index. The asset is exported
// fp16 with the classifier's own pooler and head inside and the pad masked
// with a finite -1e4, by
// `tools/encoder-models/export-coreai.py --kind cross-encoder`, which checks
// each entrypoint ranks the fixture pairs as the float32 model does.
//
// The batch unit is the chunk `ProviderPairScorer` hands over (`batchSize`
// pairs); the plan splits it onto the asset's shapes. `fixedLength` reports
// the ladder's longest shape (the export's 512, the profile's `maxSequence`)
// so the factory clamps the tokenizer to the asset should an export ever be
// shorter.

import Foundation
import CoreAI
import CorpusKit

/// Core AI-backed pair-logit inference over text pairs.
public final class CoreAIPairInference: PairInference, @unchecked Sendable {

    /// The input and output names the export fixes.
    static let inputIDsName = "input_ids"
    static let attentionMaskName = "attention_mask"
    static let tokenTypeIDsName = "token_type_ids"
    static let logitsName = "logits"

    public let backend = "coreai"
    /// The asset's longest shape: the export's 512 today, equal to the
    /// profile's `maxSequence`, so the factory's clamp does not fire.
    public var fixedLength: Int? { ladder.maxLength }

    private let model: CoreAIEntrypointModel
    /// The asset's shapes.
    let ladder: ShapeLadder
    /// The pair tokenizer, `maxTokens` = the profile's `maxSequence`.
    public let tokenizer: WordPieceTokenizer
    private let modelID: String

    /// Load `<artifact>.aimodel` from `modelDirectory` on `computeUnit` (see
    /// `CoreAIEntrypointModel` for the engine retry and the reported fallback
    /// in the order neural-engine, gpu, cpu). The caller always names the
    /// unit; the factories default it to the engine.
    ///
    /// - Throws: `EncoderError.modelUnavailable` when the directory holds no
    ///   `.aimodel`, `EncoderError.loadFailed` when the framework rejects it
    ///   or it lacks an entrypoint, the three inputs or the logits output,
    ///   `EncoderError.deadlineExceeded` when a load attempt did not return
    ///   within its bound (`CoreAICallBounds`).
    public init(modelDirectory: URL, modelID: String, tokenizer: WordPieceTokenizer,
                computeUnit: ComputePlacement.Unit) async throws {
        let assetURL = try CoreAISpanInference.locateAsset(in: modelDirectory)
        self.model = try await CoreAIEntrypointModel(
            assetURL: assetURL, modelID: modelID,
            inputNames: [Self.inputIDsName, Self.attentionMaskName, Self.tokenTypeIDsName],
            outputName: Self.logitsName, computeUnit: computeUnit)
        self.ladder = model.ladder
        self.tokenizer = tokenizer
        self.modelID = modelID
    }

    /// Where the asset was loaded to run.
    public func computePlacement() async -> ComputePlacement? {
        await model.computePlacement()
    }

    /// Re-attempt the Neural Engine when the asset asked for it and is on a
    /// fallback (`CoreAIEntrypointActor.reattemptEngine`).
    public func reattemptEngine() async {
        await model.reattemptEngine()
    }

    public func logits(query: String, spans: [String]) async throws -> [Float] {
        let pairs = spans.map { tokenizer.tokenizePair(query, $0) }
        return try await ladder.runPlanned(pairs, tokenCount: { $0.ids.count }) { chunk, shape in
            try await run(Self.batchInputs(pairs: chunk, shape: shape, padTokenID: tokenizer.padTokenID))
        }
    }

    /// The `[B, L]` row-major buffers for one chunk of pairs. `rows` is the
    /// chunk's real pair count; the buffers hold `shape.rows` rows of
    /// `shape.length` positions, the planned shape that holds the chunk.
    /// Real rows are padded with `padTokenID`,
    /// attention 1 on real tokens and 0 on the pad, segment ids 0 on the
    /// pad; the rows past `rows` are all pad and all mask 0, and `run`
    /// drops their logits. An empty pair is a real row of one masked pad
    /// position so every row has a position to read. Ids are Int16 for the
    /// reason `CoreAISpanInference.BatchInputs` gives.
    struct BatchInputs: Equatable {
        let rows: Int
        let shape: InferenceShape
        let ids: [Int16]
        let mask: [Float16]
        let types: [Int16]

        /// The asset entrypoint for the padded shape.
        var entrypoint: String { shape.entrypointName }
    }

    static func batchInputs(pairs: [PairTokens], shape: InferenceShape, padTokenID: Int32) -> BatchInputs {
        let length = shape.length
        var ids = [Int16](repeating: Int16(truncatingIfNeeded: padTokenID), count: shape.cells)
        var mask = [Float16](repeating: 0, count: shape.cells)
        var types = [Int16](repeating: 0, count: shape.cells)
        for (row, pair) in pairs.enumerated() {
            let base = row * length
            for (i, token) in pair.ids.enumerated() {
                ids[base + i] = Int16(truncatingIfNeeded: token)
                mask[base + i] = 1
                types[base + i] = i < pair.tokenTypeIDs.count ? Int16(truncatingIfNeeded: pair.tokenTypeIDs[i]) : 0
            }
        }
        return BatchInputs(rows: pairs.count, shape: shape, ids: ids, mask: mask, types: types)
    }

    /// One inference on the chunk's entrypoint: read the `[B]` logits back
    /// and keep the real rows'.
    ///
    /// - Throws: `EncoderError.modelDead` once the model is dead,
    ///   `EncoderError.deadlineExceeded` when the lookup or the prediction
    ///   overran its bound, `EncoderError.inferenceFailed` otherwise (a
    ///   `CancellationError` Core AI threw included), or `CancellationError`
    ///   when the caller was cancelled (`CoreAIEntrypointModel.run`).
    private func run(_ batch: BatchInputs) async throws -> [Float] {
        let logits = try await model.run(
            shape: batch.shape,
            inputs: [Self.inputIDsName: .int16(batch.ids), Self.attentionMaskName: .float16(batch.mask),
                     Self.tokenTypeIDsName: .int16(batch.types)])
        guard logits.shape.count == 1, logits.values.count == batch.shape.rows else {
            throw EncoderError.inferenceFailed(
                "\(modelID): '\(Self.logitsName)' is \(logits.shape) for \(batch.shape.rows) rows")
        }
        return Array(logits.values.prefix(batch.rows))
    }
}
