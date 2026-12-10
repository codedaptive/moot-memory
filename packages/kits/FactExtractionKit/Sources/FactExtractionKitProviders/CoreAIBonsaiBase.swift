#if os(macOS) && canImport(CoreAI)
import CoreAI
import FactExtractionKit
import Foundation
import ModelRuntimeKitProviders

/// Ternary Bonsai 1.7B as the lab's whole-model int2 Core AI asset
/// (`export_bonsai_coreai.py`): `main` takes `input_ids` [1, L] Int32 (right-
/// padded with the pad id) and `last_index` [1] Int32, and returns `hidden`
/// [1, H] float32, the final-norm hidden state at `last_index`. Causal
/// attention keeps the padding after the last real token from reaching it.
/// The LoRA form (`bonsai-lora.aimodel`) also takes each adapter matrix as a
/// function input named `layers.<i>.<key>.a` / `.b`, so the base stays int2
/// and the adapter is applied at run time, never merged.
///
/// Every weight is the canonical t · s16 (one scale per 128); the projections
/// multiply in fp16 and return float32 (lab 60c92c4's split precision).
///
/// The asset prefers the GPU, named explicitly: the Neural Engine refuses
/// these int2 graphs, so the engine is never asked for. On the compute
/// ladder a GPU that refuses the load leaves the CPU, the last rung, as a fallback.
struct CoreAIBonsaiBase: Sendable {
    /// Qwen3's pad id (`<|endoftext|>`), which the lab pads `input_ids` with.
    static let padID: Int32 = 151_643
    /// The unit every Bonsai asset prefers.
    static let unit: FactComputeUnit = .gpu

    let model: AIModel
    let main: InferenceFunction
    /// L, the fixed `input_ids` length the asset was built at (1,024 for the stand-ins).
    let length: Int
    /// H, the hidden width.
    let hidden: Int

    /// Loads the asset at `url` and checks `main`'s signature. Its fixed
    /// `input_ids` length must equal the package's `maxTokens`. With
    /// `adapterShapes`, `main`'s inputs must be exactly `input_ids`,
    /// `last_index` and those adapter names, each a float32 input of that
    /// shape; without, exactly the first two.
    ///
    /// - Throws: `RuntimeFailure` from the load; `FactExtractionError.invalidRequest`
    ///   for a signature that is not the Bonsai base's or a length other than `maxTokens`.
    static func load(contentsOf url: URL, name: String, adapterShapes: [String: [Int]]?, maxTokens: Int) async throws -> CoreAIBonsaiBase {
        let model = try await CoreAIModelLoad.model(contentsOf: url, preferring: unit.modelComputeUnit, name: name)
        guard let main = try model.loadFunction(named: "main") else {
            throw FactExtractionError.invalidRequest("bonsai base has no main function")
        }
        let descriptor = main.descriptor
        guard case .ndArray(let ids)? = descriptor.inputDescriptor(of: "input_ids"),
              !ids.hasDynamicShape, ids.shape.count == 2, ids.shape[0] == 1, ids.shape[1] > 0, ids.scalarType == .int32,
              case .ndArray(let last)? = descriptor.inputDescriptor(of: "last_index"),
              last.shape == [1], last.scalarType == .int32,
              case .ndArray(let hidden)? = descriptor.outputDescriptor(of: "hidden"),
              hidden.shape.count == 2, hidden.shape[0] == 1, hidden.shape[1] > 0, hidden.scalarType == .float32 else {
            throw FactExtractionError.invalidRequest("bonsai base main is not input_ids, last_index -> hidden")
        }
        guard ids.shape[1] == maxTokens else {
            throw FactExtractionError.invalidRequest("bonsai base input length \(ids.shape[1]) differs from the package's max_tokens \(maxTokens)")
        }
        let adapter = adapterShapes ?? [:]
        guard Set(descriptor.inputNames) == Set(["input_ids", "last_index"] + adapter.keys) else {
            throw FactExtractionError.invalidRequest("bonsai base inputs differ from the adapter's matrices")
        }
        for (input, shape) in adapter {
            guard case .ndArray(let matrix)? = descriptor.inputDescriptor(of: input),
                  matrix.shape == shape, matrix.scalarType == .float32 else {
                throw FactExtractionError.invalidRequest("bonsai adapter \(input) does not fit the base's input")
            }
        }
        return CoreAIBonsaiBase(model: model, main: main, length: ids.shape[1], hidden: hidden.shape[1])
    }

    /// A judge's `maxTokens` is in 1...2047, as the package rule and Rust's
    /// judges require, so a judge built directly refuses what Rust refuses.
    ///
    /// - Throws: `FactExtractionError.invalidRequest`, with Rust's reason.
    static func checkMaxTokens(_ maxTokens: Int) throws {
        guard (1...BonsaiJudgeText.tokenCap).contains(maxTokens) else {
            throw FactExtractionError.invalidRequest("bonsai judge: max_tokens \(maxTokens) is outside 1..=\(BonsaiJudgeText.tokenCap)")
        }
    }

    /// The hidden state at the last of `ids`, with `adapter` as extra inputs.
    /// The judges check every text against the package's `max_tokens` (which
    /// equals L, checked at load) before calling this.
    ///
    /// - Throws: `FactExtractionError.inferenceFailed` for an empty text or one
    ///   longer than L (`BonsaiJudgeText.checkLengths`), or output that is not
    ///   [1, H] float32.
    func lastHidden(_ ids: [Int32], adapter: [String: NDArray] = [:]) async throws -> [Float] {
        try BonsaiJudgeText.checkLengths([ids], maxTokens: length)
        var inputs = adapter
        inputs["input_ids"] = NDArray(scalars: ids + Array(repeating: Self.padID, count: length - ids.count), shape: [1, length])
        inputs["last_index"] = NDArray(scalars: [Int32(ids.count - 1)], shape: [1])
        await CoreAIExecutionGate.shared.acquire()
        defer { CoreAIExecutionGate.shared.release() }
        var output = try await main.run(inputs: inputs)
        guard let array = output.remove("hidden")?.ndArray, array.scalarType == .float32,
              let values = array.view(as: Float.self).contiguousElements, values.count == hidden else {
            throw FactExtractionError.inferenceFailed("bonsai base output is not [1, \(hidden)] float32")
        }
        // `values` is a borrowed span that cannot escape; copy it by index.
        var copy: [Float] = []
        copy.reserveCapacity(hidden)
        for index in 0..<hidden { copy.append(values[index]) }
        return copy
    }
}
#endif
