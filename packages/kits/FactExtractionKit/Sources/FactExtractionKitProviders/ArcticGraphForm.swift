import FactExtractionKit
import ModelRuntimeKit

#if os(macOS) && canImport(CoreAI)
import CoreAI

/// The two Arctic Core AI graph forms the product loads.
enum ArcticGraphForm: Equatable {
    /// The standalone selector's float32 graph: `main`, Int32 `input_ids` and
    /// `attention_mask` [1, 512], one float32 output per head at its label
    /// count. The engine refuses float32 and Int32, so it prefers the GPU.
    case standalone
    /// A finder member's fp16 engine graphs: `main_l<L>` for each listed L,
    /// Int16 `input_ids` (the 30,522-token vocabulary fits) and Float16
    /// `attention_mask` [1, L], an fp16 `categories` output padded to a multiple
    /// of 32 (`EngineOutput`). Prefers the Neural Engine.
    case finderMember

    /// The smallest listed graph that fits the tokens, including [CLS] and [SEP].
    static func graphLength(tokens: Int, lengths: [Int]) -> Int? {
        lengths.first { $0 >= tokens }
    }

    /// The entrypoint the form exports for `length` positions.
    func entrypoint(length: Int) -> String { self == .standalone ? "main" : "main_l\(length)" }
    /// The unit the form prefers unless the factory names one; the ladder
    /// moves down from it.
    var unit: FactComputeUnit { self == .standalone ? .gpu : .neuralEngine }

    /// The graph for each of `lengths`, keyed by length: `load` gets the
    /// form's entrypoint for that length, and every head in `headOrder` must be
    /// among the graph's `outputs`.
    ///
    /// - Throws: when `load` returns no graph, `RuntimeFailure.unsupportedPackage`
    ///   for `.standalone` and `RuntimeFailure.assetMismatch` for `.finderMember`
    ///   (R-347); `RuntimeFailure.assetMismatch` in both forms when a graph lacks
    ///   a head in `headOrder`; an error `load` throws passes unchanged.
    func graphs<Graph>(lengths: [Int], headOrder: [String], outputs: (Graph) -> [String],
                       load: (String) throws -> Graph?) throws -> [Int: Graph] {
        var graphs: [Int: Graph] = [:]
        for length in lengths {
            guard let graph = try load(entrypoint(length: length)) else {
                throw self == .standalone ? RuntimeFailure.unsupportedPackage : RuntimeFailure.assetMismatch
            }
            guard Set(headOrder).isSubset(of: Set(outputs(graph))) else { throw RuntimeFailure.assetMismatch }
            graphs[length] = graph
        }
        return graphs
    }

    /// The graph's inputs for one span's tokens, padded to `length` positions
    /// with `padTokenID`. Standalone callers use 512.
    ///
    /// - Throws: `RuntimeFailure.requestLimitExceeded` over `length` tokens;
    ///   `RuntimeFailure.inferenceFailed` for a finder member id outside Int16.
    func inputs(tokens: [Int32], padTokenID: Int32, length: Int) throws -> [String: NDArray] {
        guard tokens.count <= length else { throw RuntimeFailure.requestLimitExceeded }
        let ids = tokens + Array(repeating: padTokenID, count: length - tokens.count)
        switch self {
        case .standalone:
            let mask = Array(repeating: Int32(1), count: tokens.count) + Array(repeating: Int32(0), count: length - tokens.count)
            return ["input_ids": NDArray(scalars: ids, shape: [1, length]), "attention_mask": NDArray(scalars: mask, shape: [1, length])]
        case .finderMember:
            return ["input_ids": NDArray(scalars: try EngineOutput.int16IDs(ids), shape: [1, length]),
                    "attention_mask": NDArray(scalars: EngineOutput.mask(real: tokens.count, length: length), shape: [1, length])]
        }
    }

    /// One head's logits from its output array, `count` labels.
    ///
    /// - Throws: `RuntimeFailure.inferenceFailed` when the array is not the
    ///   form's type and width.
    func logits(_ array: NDArray, count: Int) throws -> [Float] {
        switch self {
        case .standalone:
            guard let values = array.view(as: Float.self).contiguousElements, values.count == count else {
                throw RuntimeFailure.inferenceFailed
            }
            var copied: [Float] = []
            for index in 0..<values.count { copied.append(values[index]) }
            return copied
        case .finderMember:
            return try EngineOutput.leading(array, count: count)
        }
    }
}
#endif
