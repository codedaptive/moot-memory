import FactExtractionKit
import Foundation

/// The Qwen3 tokenizer as the Bonsai judges use it: the package's
/// `tokenizer.json` encoding as the lab's `tok(text, add_special_tokens=False)`
/// (the file's NFC normalizer applied, every added token split out, so a
/// rendered `<|im_start|>` is its id).
struct BonsaiTokenizer: Sendable {
    let codec: NuExtractQwenTokenizer

    /// - Throws: `FactExtractionError.invalidRequest` for an unreadable or malformed file.
    init(url: URL) throws {
        do { codec = try NuExtractQwenTokenizer(tokenizerJSON: url, applyNormalizer: true) }
        catch { throw FactExtractionError.invalidRequest("bonsai judge tokenizer is invalid") }
    }

    /// `headsTexts` as token ids, truncated as the lab truncates them: the
    /// state keeps its last 2,047 tokens and each answer its first 2,047.
    func headsIDs(_ candidate: FactJudgeCandidate, spanText: String) -> [[Int32]] {
        let texts = BonsaiJudgeText.headsTexts(candidate, spanText: spanText)
        let cap = BonsaiJudgeText.tokenCap
        return [Array(codec.encode(texts[0]).suffix(cap)), Array(codec.encode(texts[1]).prefix(cap)),
                Array(codec.encode(texts[2]).prefix(cap))]
    }

    /// `loraPrompt` as token ids, never cut (`e6_bonsai.encode` refuses an
    /// overlong prompt rather than truncating; the judge refuses one over the
    /// package's `max_tokens`).
    func loraIDs(_ candidate: FactJudgeCandidate, spanText: String) -> [Int32] {
        codec.encode(BonsaiJudgeText.loraPrompt(candidate, spanText: spanText))
    }

    /// `e6_bonsai.answer_ids`: the sorted distinct first tokens of the yes
    /// words and of the no words.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` when a word has no token.
    func answerIDs() throws -> (yes: [Int32], no: [Int32]) {
        func first(_ words: [String]) throws -> [Int32] {
            try Array(Set(words.map { word -> Int32 in
                guard let id = codec.encode(word).first else { throw FactExtractionError.invalidRequest("bonsai answer word has no token") }
                return id
            })).sorted()
        }
        return (try first(BonsaiJudgeText.yesWords), try first(BonsaiJudgeText.noWords))
    }
}
