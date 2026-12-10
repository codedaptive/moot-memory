#if os(macOS) && canImport(CoreAI)
import CoreAI
import FactExtractionKit
import Foundation
import ModelRuntimeKitProviders

/// `bonsai-heads-v1` on Core AI (contract 2.0.1 C17): the frozen
/// Bonsai base and the lab's heads asset (`heads.aimodel`: `state`, `true`,
/// `false` [1, H] float32 hidden states, unnormalised -> `p_true` [1]; it
/// L2-normalises its inputs, runs the state and answer heads and returns
/// softmax([s·cos(state, true), s·cos(state, false)])[0] with
/// s = min(exp(logit_scale), 100), exactly `e6_heads.p_true`). Each of the
/// three texts (`BonsaiJudgeText.headsTexts`) is encoded once. Both assets load
/// on the GPU on the first call. Rust twin: `CandleBonsaiHeadsJudge`.
public actor CoreAIBonsaiHeadsJudge: FactJudge {
    private struct Loaded: Sendable {
        let base: CoreAIBonsaiBase
        let heads: InferenceFunction
        let headsModel: AIModel
    }
    private let tokenizer: BonsaiTokenizer
    private let maxTokens: Int
    private let load: BonsaiModelLoad<Loaded>

    /// A judge over the package's `base` asset, `heads` asset and `tokenizer`,
    /// refusing a text over `maxTokens` (the package's). The tokenizer is read
    /// now; the two assets compile on the first call.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` for a `maxTokens` outside
    ///   1...2047 or an invalid tokenizer.
    public init(base: URL, heads: URL, tokenizer: URL, maxTokens: Int) throws {
        try CoreAIBonsaiBase.checkMaxTokens(maxTokens)
        self.tokenizer = try BonsaiTokenizer(url: tokenizer)
        self.maxTokens = maxTokens
        load = BonsaiModelLoad {
            let base = try await CoreAIBonsaiBase.load(contentsOf: base, name: "bonsai-heads base", adapterShapes: nil,
                                                       maxTokens: maxTokens)
            let model = try await CoreAIModelLoad.model(contentsOf: heads, preferring: CoreAIBonsaiBase.unit.modelComputeUnit,
                                                         name: "bonsai heads")
            guard let main = try model.loadFunction(named: "main") else {
                throw FactExtractionError.invalidRequest("bonsai heads asset has no main function")
            }
            let vector = [1, base.hidden]
            for input in ["state", "true", "false"] {
                guard case .ndArray(let d)? = main.descriptor.inputDescriptor(of: input), d.shape == vector, d.scalarType == .float32 else {
                    throw FactExtractionError.invalidRequest("bonsai heads input \(input) is not [1, \(base.hidden)] float32")
                }
            }
            guard Set(main.descriptor.inputNames) == ["state", "true", "false"],
                  case .ndArray(let p)? = main.descriptor.outputDescriptor(of: "p_true"), p.shape == [1], p.scalarType == .float32 else {
                throw FactExtractionError.invalidRequest("bonsai heads asset is not state, true, false -> p_true")
            }
            return Loaded(base: base, heads: main, headsModel: model)
        }
    }

    /// The three texts' token ids for `candidate` on `spanText`.
    public nonisolated func ids(_ candidate: FactJudgeCandidate, spanText: String) -> [[Int32]] {
        tokenizer.headsIDs(candidate, spanText: spanText)
    }

    /// P(true) for `candidate` on `spanText`.
    public func score(_ candidate: FactJudgeCandidate, spanText: String) async throws -> Double {
        // Every text is checked before the model loads or runs, in state, true, false order (as Rust).
        let texts = ids(candidate, spanText: spanText)
        try BonsaiJudgeText.checkLengths(texts, maxTokens: maxTokens)
        let loaded = try await load.value()
        var hidden: [[Float]] = []
        for text in texts { hidden.append(try await loaded.base.lastHidden(text)) }
        let shape = [1, loaded.base.hidden]
        await CoreAIExecutionGate.shared.acquire()
        defer { CoreAIExecutionGate.shared.release() }
        var output = try await loaded.heads.run(inputs: [
            "state": NDArray(scalars: hidden[0], shape: shape),
            "true": NDArray(scalars: hidden[1], shape: shape),
            "false": NDArray(scalars: hidden[2], shape: shape)])
        guard let array = output.remove("p_true")?.ndArray, let values = array.view(as: Float.self).contiguousElements,
              values.count == 1 else { throw FactExtractionError.inferenceFailed("bonsai heads output is not one p_true") }
        return Double(values[0])
    }

    /// The on-device verdict: `score`'s confidence. The source's access
    /// posture is not consulted, because nothing leaves the device.
    public func judge(_ candidate: FactJudgeCandidate, spanText: String, source: FactSourceAccess) async throws -> FactJudgment {
        .local(confidence: try await score(candidate, spanText: spanText))
    }
}
#endif
