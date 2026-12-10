import FactExtractionKit
import Foundation

/// The text each Bonsai judge scores, rendered exactly as the lab does
/// (the model lab's reference implementation in `extractor/e6_heads.py` and `extractor/e6_bonsai.py`), so the
/// token ids, and so the scores, are the lab's. Pure string work: no model, no tokenizer.
/// Rust twin: `fact_extraction_kit_providers::bonsai_judge_text`; both are
/// pinned by `Tests/Conformance/fact_judge_models_v1.json`.
public enum BonsaiJudgeText {
    /// `bonsai-heads-v1`'s `prompt_format`: the claim as `e6_heads.claim_text`.
    public static let headsPromptFormat = "bonsai-heads-claim-v1"
    /// `bonsai-lora-v1`'s `prompt_format`: the claim as `e6_data.build_judge`'s
    /// JSON inside `e6_bonsai.PROMPT`, through the Qwen3 chat template.
    public static let loraPromptFormat = "bonsai-lora-chat-v1"
    /// The lab's token cap for every judge text (`e6_heads.MAX_LEN - 1`): a
    /// heads state keeps its last 2,047 tokens and an answer its first 2,047.
    /// It is also the largest `max_tokens` a package may state, so the
    /// package's limit, not the lab's 2,048-token LoRA refusal
    /// (`e6_bonsai.MAXTOK`), is the one a text meets.
    public static let tokenCap = 2047

    /// The refusal for a judge text of `tokens` tokens when the package takes
    /// at most `maxTokens`, or nil when it fits. The package states its limit
    /// (`max_tokens`, the Core AI base's fixed input length, which the candle
    /// package carries too), so both ports refuse the same texts with this
    /// same reason. A refused text fails the source as `inferenceFailed`.
    public static func lengthRefusal(tokens: Int, maxTokens: Int) -> String? {
        tokens > maxTokens ? "bonsai judge: text is \(tokens) tokens, over the package's max_tokens \(maxTokens)" : nil
    }

    /// Throws `lengthRefusal` for the first of `texts` over `maxTokens`, or
    /// for an empty one.
    static func checkLengths(_ texts: [[Int32]], maxTokens: Int) throws {
        for text in texts {
            guard !text.isEmpty else { throw FactExtractionError.inferenceFailed("bonsai judge: a judge text has no tokens") }
            if let reason = lengthRefusal(tokens: text.count, maxTokens: maxTokens) { throw FactExtractionError.inferenceFailed(reason) }
        }
    }
    /// The answer words whose first tokens `e6_bonsai.answer_ids` collects.
    static let yesWords = ["Yes", "yes", " yes", " Yes"]
    static let noWords = ["No", "no", " no", " No"]

    /// Python's `str.isspace()` set, which `str.strip()` removes: the lab
    /// strips the span with it before building the heads state. Foundation's
    /// `whitespacesAndNewlines` differs (it omits U+001C...U+001F), so the set
    /// is spelled out.
    static func isPythonSpace(_ scalar: Unicode.Scalar) -> Bool {
        switch scalar.value {
        case 0x09...0x0D, 0x1C...0x20, 0x85, 0xA0, 0x1680, 0x2000...0x200A, 0x2028, 0x2029, 0x202F, 0x205F, 0x3000:
            return true
        default:
            return false
        }
    }

    /// `text.strip()` as Python does it.
    public static func pythonStrip(_ text: String) -> String {
        let scalars = Array(text.unicodeScalars)
        guard let first = scalars.firstIndex(where: { !isPythonSpace($0) }),
              let last = scalars.lastIndex(where: { !isPythonSpace($0) }) else { return "" }
        var view = String.UnicodeScalarView()
        view.append(contentsOf: scalars[first...last])
        return String(view)
    }

    /// The field names in Python's sort order: by Unicode scalar values, which
    /// is how `sort_keys` orders them (Swift's `String <` compares canonical
    /// equivalents, a different order outside ASCII).
    static func sortedNames(_ fields: [String: String]) -> [String] {
        fields.keys.sorted { $0.unicodeScalars.lexicographicallyPrecedes($1.unicodeScalars) }
    }

    /// `e6_heads.claim_text`: the template with `_` as space, then the
    /// non-empty fields as `name: value` joined by `; `, in name order (the
    /// lab's candidate comes from JSON written with `sort_keys`), in parentheses.
    public static func headsClaim(_ candidate: FactJudgeCandidate) -> String {
        let fields = sortedNames(candidate.fields).compactMap { name -> String? in
            guard let value = candidate.fields[name], !value.isEmpty else { return nil }
            return "\(name): \(value)"
        }
        return "\(candidate.template.replacingOccurrences(of: "_", with: " ")) (\(fields.joined(separator: "; ")))"
    }

    /// `e6_heads.texts`: the state, the true answer and the false answer.
    public static func headsTexts(_ candidate: FactJudgeCandidate, spanText: String) -> [String] {
        let instruction = "The text states this fact: " + headsClaim(candidate)
        return [pythonStrip(spanText) + "\n\n" + instruction,
                "true: Yes. This is true: " + instruction,
                "false: No. This is false: " + instruction]
    }

    /// `e6_data.build_judge`'s claim: `{"template", "fields"}` as
    /// `json.dumps(candidate, ensure_ascii=False, sort_keys=True)`. Every field
    /// is kept, empty or not, as the lab keeps them; the variant is not part of
    /// the lab's candidate.
    public static func loraClaim(_ candidate: FactJudgeCandidate) -> String {
        let fields = sortedNames(candidate.fields).map { pythonJSONString($0) + ": " + pythonJSONString(candidate.fields[$0]!) }
        return "{\"fields\": {" + fields.joined(separator: ", ") + "}, \"template\": " + pythonJSONString(candidate.template) + "}"
    }

    /// `e6_bonsai.encode`'s text before tokenizing: `PROMPT` as the single
    /// user message of the Qwen3 chat template with `add_generation_prompt`
    /// and `enable_thinking=False` (the template's empty think block). The span
    /// text is used as given, as the lab's prompt uses `r['text']` unstripped.
    public static func loraPrompt(_ candidate: FactJudgeCandidate, spanText: String) -> String {
        "<|im_start|>user\nSource text:\n\"\"\"\n" + spanText + "\n\"\"\"\n\nClaim: " + loraClaim(candidate)
            + "\n\nDoes the source text state this claim? Answer yes only if the text itself asserts it as true "
            + "(not negated, not merely hoped, planned, asked or hypothetical, and not a different value). "
            + "Otherwise answer no. Reply with exactly one word: yes or no.<|im_end|>\n"
            + "<|im_start|>assistant\n<think>\n\n</think>\n\n"
    }

    /// A JSON string as Python's `json.dumps(..., ensure_ascii=False)` writes
    /// it: `"` and `\` escaped, `\b \f \n \r \t` by name, every other control
    /// character below U+0020 as `\u00xx` (lowercase hex), everything else as is.
    public static func pythonJSONString(_ text: String) -> String {
        var out = "\""
        for scalar in text.unicodeScalars {
            switch scalar.value {
            case 0x22: out += "\\\""
            case 0x5C: out += "\\\\"
            case 0x08: out += "\\b"
            case 0x0C: out += "\\f"
            case 0x0A: out += "\\n"
            case 0x0D: out += "\\r"
            case 0x09: out += "\\t"
            case 0..<0x20: out += String(format: "\\u%04x", scalar.value)
            default: out.unicodeScalars.append(scalar)
            }
        }
        return out + "\""
    }
}
