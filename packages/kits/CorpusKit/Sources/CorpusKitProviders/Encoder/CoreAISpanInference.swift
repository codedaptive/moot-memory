// CoreAISpanInference.swift
//
// The batched span-encoder seam on the Core AI framework (ADR-028 E3, E4).
// Loads the `<artifact>.aimodel` the bundling unit places beside `vocab.txt`
// through `CoreAIEntrypointModel` (the Neural Engine load policy) and runs
// ONE inference per chunk of texts: Int16 `input_ids` and a Float16
// `attention_mask` of shape `[B, L]`, the smallest `InferenceShape` of the
// asset's ladder that holds the chunk, on the asset's entrypoint for that
// shape (`r<B>_l<L>`). It reads the fp16 `pooled` output of shape `[B, dim]`
// (E4) as `Float`, dropping the padded rows. The texts are sorted by token
// count and cut into chunks by the ladder's plan, and every vector is
// written back to its text's index.
//
// The asset is exported fp16 with the profile's pooling (CLS for Arctic,
// masked mean for MiniLM) baked in and the pad masked with a finite -1e4,
// by `tools/encoder-models/export-coreai.py`, so a padded row cannot be
// pooled wrongly here and nothing is reduced on this side. The export
// checks each entrypoint against the float32 model (minimum cosine 0.9997,
// the Neural Engine's own fp16 arithmetic).
//
// The one Apple seam (ADR-029): the product floor is macOS 27 and iOS 27,
// where Core AI is present.

import Foundation
import CorpusKit

import CoreAI

/// Core AI-backed pooled inference over a batch of texts.
public final class CoreAISpanInference: SpanInference, @unchecked Sendable {

    /// The input and output names the export fixes (`export-coreai.py`).
    static let inputIDsName = "input_ids"
    static let attentionMaskName = "attention_mask"
    static let pooledName = "pooled"

    private let model: CoreAIEntrypointModel
    /// The asset's shapes; a call of more texts than its largest row count
    /// is split by the plan, so `encoder_batch` may exceed it safely.
    let ladder: ShapeLadder
    private let tokenizer: any Tokenizer
    private let dim: Int
    private let modelID: String

    /// Load `<artifact>.aimodel` from `modelDirectory` on `computeUnit` (see
    /// `CoreAIEntrypointModel` for the engine retry and the reported fallback
    /// in the order neural-engine, gpu, cpu). The caller always names the
    /// unit; the factories default it to the engine.
    ///
    /// - Throws: `EncoderError.modelUnavailable` when the directory holds no
    ///   `.aimodel`, `EncoderError.loadFailed` when the framework rejects it
    ///   or it lacks an entrypoint, the two inputs or the pooled output,
    ///   `EncoderError.deadlineExceeded` when a load attempt did not return
    ///   within its bound (`CoreAICallBounds`).
    public init(modelDirectory: URL, spec: EncoderModelSpec, tokenizer: any Tokenizer,
                computeUnit: ComputePlacement.Unit) async throws {
        let assetURL = try Self.locateAsset(in: modelDirectory)
        self.model = try await CoreAIEntrypointModel(
            assetURL: assetURL, modelID: spec.modelID, functionPrefix: "",
            inputNames: [Self.inputIDsName, Self.attentionMaskName], outputName: Self.pooledName, computeUnit: computeUnit)
        self.ladder = model.ladder
        self.tokenizer = tokenizer
        self.dim = spec.dim
        self.modelID = spec.modelID
    }

    /// The `.aimodel` in `directory`, if any.
    static func locateAsset(in directory: URL) throws -> URL {
        let entries: [URL]
        do {
            entries = try FileManager.default.contentsOfDirectory(
                at: directory, includingPropertiesForKeys: nil, options: [.skipsHiddenFiles])
        } catch {
            throw EncoderError.modelUnavailable("\(directory.path): \(error)")
        }
        guard let asset = entries.first(where: { $0.pathExtension == "aimodel" }) else {
            throw EncoderError.modelUnavailable("\(directory.path): no .aimodel")
        }
        return asset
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

    public func pooledBatch(_ texts: [String]) async throws -> [[Float]] {
        var out = [[Float]](repeating: [], count: texts.count)
        // Empty text has no vector (the `SpanInference` contract); only the
        // rest is tokenised and sent.
        var live: [(index: Int, tokens: [Int32])] = []
        for (index, text) in texts.enumerated() where !text.isEmpty {
            live.append((index, tokenizer.tokenize(text)))
        }
        let vectors = try await ladder.runPlanned(live, tokenCount: { $0.tokens.count }) { chunk, shape in
            try await run(Self.batchInputs(tokenLists: chunk.map(\.tokens), shape: shape, padTokenID: tokenizer.padTokenID))
        }
        for (entry, vector) in zip(live, vectors) {
            out[entry.index] = vector
        }
        return out
    }

    /// One inference on the chunk's entrypoint: read `[B, dim]` back and
    /// keep the real rows.
    ///
    /// - Throws: `EncoderError.modelDead` once the model is dead,
    ///   `EncoderError.deadlineExceeded` when the lookup or the prediction
    ///   overran its bound, `EncoderError.inferenceFailed` otherwise (a
    ///   `CancellationError` Core AI threw included), or `CancellationError`
    ///   when the caller was cancelled (`CoreAIEntrypointModel.run`).
    private func run(_ batch: BatchInputs) async throws -> [[Float]] {
        let pooled = try await model.run(
            shape: batch.shape,
            inputs: [Self.inputIDsName: .int16(batch.ids), Self.attentionMaskName: .float16(batch.mask)])
        guard pooled.shape.count == 2, pooled.values.count == batch.shape.rows * dim else {
            throw EncoderError.inferenceFailed(
                "\(modelID): '\(Self.pooledName)' is \(pooled.shape) for \(batch.shape.rows) rows of \(dim)")
        }
        return (0..<batch.rows).map { row in Array(pooled.values[(row * dim)..<((row + 1) * dim)]) }
    }
}
