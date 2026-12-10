#if os(macOS) && canImport(CoreAI)
import CoreAI
import FactExtractionKit
import Foundation
import ModelRuntimeKitProviders

/// `bonsai-lora-v1` on Core AI (contract 2.0.1 C17): the LoRA
/// form of the Bonsai base with the package's adapter fed as its `layers.<i>.<key>.a`
/// [8, in] and `.b` [out, 8] inputs (`y += 20 · (x Aᵀ) Bᵀ` inside the graph),
/// over the chat prompt (`BonsaiJudgeText.loraPrompt`). P(true) =
/// sigmoid(logsumexp(yes rows · h) − logsumexp(no rows · h)), exactly
/// `e6_bonsai`'s score: the LM head is tied to the embedding, and the asset
/// returns only `hidden`, so the package carries the 8 rows the score reads
/// (`answer_rows.safetensors`, `token.<id>` [H], the canonical t · s16). The
/// asset loads on the GPU on the first call. Rust twin: `CandleBonsaiLoRAJudge`.
public actor CoreAIBonsaiLoRAJudge: FactJudge {
    /// `e6_bonsai.RANK`: every adapter matrix's rank.
    static let rank = 8
    private struct Loaded: Sendable {
        let base: CoreAIBonsaiBase
        let adapter: [String: NDArray]
    }
    private let tokenizer: BonsaiTokenizer
    private let yesRows: [[Float]]
    private let noRows: [[Float]]
    private let maxTokens: Int
    private let load: BonsaiModelLoad<Loaded>

    /// A judge over the package's LoRA `base` asset, `adapter`, `answerRows`
    /// and `tokenizer`, refusing a prompt over `maxTokens` (the package's).
    /// The tokenizer and both safetensors files are read and checked now; the
    /// asset compiles on the first call.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` for a `maxTokens` outside
    ///   1...2047, an invalid tokenizer, an adapter that is not exactly
    ///   `.a` [8, in] / `.b` [out, 8] pairs, or answer rows that are not
    ///   exactly one equal-width row per answer id.
    public init(base: URL, adapter: URL, answerRows: URL, tokenizer: URL, maxTokens: Int) throws {
        try CoreAIBonsaiBase.checkMaxTokens(maxTokens)
        try self.init(base: base, adapter: adapter, answerRows: answerRows,
                      tokenizer: BonsaiTokenizer(url: tokenizer), maxTokens: maxTokens)
    }

    /// A judge reusing a parsed tokenizer, with the same asset and token-limit checks as the URL initializer.
    internal init(base: URL, adapter: URL, answerRows: URL, tokenizer: BonsaiTokenizer, maxTokens: Int) throws {
        try CoreAIBonsaiBase.checkMaxTokens(maxTokens)
        self.tokenizer = tokenizer
        self.maxTokens = maxTokens
        let (yes, no) = try tokenizer.answerIDs()
        let rows = try SafetensorsFile(contentsOf: answerRows, what: "bonsai answer rows")
        guard Set(rows.tensors.keys) == Set((yes + no).map { "token.\($0)" }),
              let width = rows.tensors.values.first?.shape.first, width > 0,
              rows.tensors.values.allSatisfy({ $0.shape == [width] }) else {
            throw FactExtractionError.invalidRequest("bonsai answer rows are not one row per answer id")
        }
        yesRows = yes.map { rows.tensors["token.\($0)"]!.values }
        noRows = no.map { rows.tensors["token.\($0)"]!.values }
        let matrices = try SafetensorsFile(contentsOf: adapter, what: "bonsai adapter").tensors
        try Self.checkPairs(matrices)
        let shapes = matrices.mapValues(\.shape)
        load = BonsaiModelLoad {
            let base = try await CoreAIBonsaiBase.load(contentsOf: base, name: "bonsai-lora base", adapterShapes: shapes,
                                                       maxTokens: maxTokens)
            guard base.hidden == width else { throw FactExtractionError.invalidRequest("bonsai answer rows differ from the base's width") }
            return Loaded(base: base, adapter: matrices.mapValues { NDArray(scalars: $0.values, shape: $0.shape) })
        }
    }

    /// Every name is `layers.<i>.<key>.a` or `.b` with both of the pair present,
    /// `.a` [8, in] and `.b` [out, 8]. Which layers and keys the base adapts is
    /// checked against its inputs when it loads.
    static func checkPairs(_ matrices: [String: SafetensorsFile.Tensor]) throws {
        guard !matrices.isEmpty else { throw FactExtractionError.invalidRequest("bonsai adapter holds no tensors") }
        for (name, tensor) in matrices {
            let pair: String, isA: Bool
            if name.hasSuffix(".a") { (pair, isA) = (String(name.dropLast(2)) + ".b", true) }
            else if name.hasSuffix(".b") { (pair, isA) = (String(name.dropLast(2)) + ".a", false) }
            else { throw FactExtractionError.invalidRequest("bonsai adapter holds \(name), which is not an .a/.b matrix") }
            guard name.hasPrefix("layers."), let other = matrices[pair], tensor.shape.count == 2, other.shape.count == 2,
                  isA ? (tensor.shape[0] == rank && other.shape[1] == rank) : (tensor.shape[1] == rank && other.shape[0] == rank) else {
                throw FactExtractionError.invalidRequest("bonsai adapter \(name) is not a rank-\(rank) pair")
            }
        }
    }

    /// The prompt's token ids for `candidate` on `spanText`.
    public nonisolated func ids(_ candidate: FactJudgeCandidate, spanText: String) -> [Int32] {
        tokenizer.loraIDs(candidate, spanText: spanText)
    }

    /// P(true) for `candidate` on `spanText`.
    public func score(_ candidate: FactJudgeCandidate, spanText: String) async throws -> Double {
        // The prompt is checked before the model loads or runs.
        let prompt = ids(candidate, spanText: spanText)
        try BonsaiJudgeText.checkLengths([prompt], maxTokens: maxTokens)
        let loaded = try await load.value()
        let h = try await loaded.base.lastHidden(prompt, adapter: loaded.adapter)
        // Each logit is a row · h dot product, summed in Double; logsumexp is shifted by its maximum.
        func logSumExp(_ rows: [[Float]]) -> Double {
            let logits = rows.map { row in zip(row, h).reduce(0.0) { $0 + Double($1.0) * Double($1.1) } }
            let top = logits.max()!
            return top + log(logits.reduce(0.0) { $0 + exp($1 - top) })
        }
        let margin = logSumExp(yesRows) - logSumExp(noRows)
        return 1 / (1 + exp(-margin))
    }

    /// The on-device verdict: `score`'s confidence. The source's access
    /// posture is not consulted, because nothing leaves the device.
    public func judge(_ candidate: FactJudgeCandidate, spanText: String, source: FactSourceAccess) async throws -> FactJudgment {
        .local(confidence: try await score(candidate, spanText: spanText))
    }
}
#endif
