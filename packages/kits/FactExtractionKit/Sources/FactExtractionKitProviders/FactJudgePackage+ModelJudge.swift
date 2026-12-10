import CryptoKit
import FactExtractionKit
import Foundation
import ModelRuntimeKit

extension FactJudgePackage {
    /// The model judge the package names, from its validated role paths and,
    /// for `cross-encoder-judge-v2` (exactly when it is non-nil), its validated
    /// `crossEncoder` fields. A cross-encoder's load prefers `startChip`, the
    /// manifest's `start_chip`. A judge reads its tokenizer here; its Core AI
    /// assets compile on its first call.
    static func modelJudge(directory: URL, architecture: String, files: [String: String], maxTokens: Int,
                           crossEncoder: CrossEncoderV2Manifest?, startChip: FactComputeUnit) throws -> any FactJudge {
        #if os(macOS) && canImport(CoreAI)
        let url = { (role: String) in directory.appendingPathComponent(files[role]!) }
        switch (architecture, crossEncoder) {
        case (bonsaiHeadsArchitecture, _):
            return try CoreAIBonsaiHeadsJudge(base: url("base"), heads: url("heads"), tokenizer: url("tokenizer"), maxTokens: maxTokens)
        case (crossEncoderArchitecture, _):
            return CrossEncoderJudge(tokenizer: try CrossEncoderTokenizer(url: url("tokenizer")),
                                     scorer: CoreAICrossEncoderScorer(asset: url("model"), maxTokens: maxTokens, preferring: startChip), maxTokens: maxTokens)
        case (_, let fields?):
            return CrossEncoderJudge(tokenizer: try CrossEncoderTokenizer(url: url("tokenizer")),
                                     scorer: CoreAICrossEncoderV2Scorer(asset: url("model"), fields: fields, preferring: startChip),
                                     maxTokens: maxTokens, format: .chunkmaxV2, rungs: fields.rungs)
        default:
            return try CoreAIBonsaiLoRAJudge(base: url("base"), adapter: url("adapter"), answerRows: url("answer_rows"),
                                             tokenizer: url("tokenizer"), maxTokens: maxTokens)
        }
        #else
        throw FactExtractionError.invalidRequest("this build has no Core AI runtime for a model judge")
        #endif
    }
}
