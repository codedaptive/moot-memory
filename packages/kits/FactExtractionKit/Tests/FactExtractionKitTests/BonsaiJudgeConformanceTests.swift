import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import FactExtractionKitTestSupport
import Foundation
import Testing

/// The two Bonsai judges against the shared vectors
/// `Tests/Conformance/fact_judge_models_v1.json` (the lab's
/// `export_bonsai_judges.py reference`: per judge, 20 cases with the span, the
/// claim as that judge renders it, the exact Qwen3 token ids and the lab's
/// P(true) from the canonical fp32 model), and the Bonsai package rules.
///
/// Always run: each judge's rendering of every case and its token ids, through
/// the vendored Bonsai tokenizer (`bonsai_tokenizer_v1.json`, the export's
/// `tokenizer.json` byte for byte), must equal the lab's exactly; the package
/// rules refuse a wrong runtime, architecture, prompt format or role map; the
/// safetensors reader refuses malformed files.
///
/// Skipped unless set (run one at a time, so one model is resident):
/// - `MOOT_BONSAI_HEADS_JUDGE` names an exported coreai `bonsai-heads-v1`
///   package, `MOOT_BONSAI_LORA_JUDGE` a coreai `bonsai-lora-v1` package: the
///   package loads through `FactJudgePackage` and every case's P(true) must be
///   within 0.01 of the lab's;
/// - `MOOT_BONSAI_LORA_NONZERO` (with `MOOT_BONSAI_LORA_JUDGE`) names a
///   directory with a non-zero `adapter.safetensors` and the lab's
///   `reference.json` for it (the stand-in adapter has B = 0, so it cannot
///   show the adapter is applied): every row within 0.01 of the lab, and at
///   least one row more than 0.01 from the zero adapter's score.
///
/// The Rust twin is `rust-providers/tests/fact_judge_models_conformance.rs` on
/// the candle packages.
@Suite struct BonsaiJudgeConformanceTests {
    /// The plan's round-trip bound (A1, the lab's `export_bonsai_judges.BAR`):
    /// the reference is the canonical fp32 PyTorch model and the Core AI base
    /// multiplies in fp16, so P(true) is held to 0.01, not to bit equality.
    static let tolerance = 0.01
    static let conformance = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("Conformance")

    struct Vectors: Decodable {
        struct Judges: Decodable {
            let heads: Heads
            let lora: LoRA
            enum CodingKeys: String, CodingKey { case heads = "bonsai-heads-v1", lora = "bonsai-lora-v1" }
        }
        /// `extra_cases`: synthetic rows the validation cases do not reach (an empty field, control
        /// characters, a text over the package's max_tokens, marked `over_limit`).
        struct Heads: Decodable {
            let cases: [HeadsCase], extraCases: [HeadsCase]
            enum CodingKeys: String, CodingKey { case cases, extraCases = "extra_cases" }
        }
        struct HeadsCase: Decodable {
            let rowID: String, text: String, claim: String
            let stateIDs: [Int32], trueIDs: [Int32], falseIDs: [Int32]
            let pTrue: Double
            let overLimit: Bool?
            enum CodingKeys: String, CodingKey {
                case rowID = "row_id", text, claim, stateIDs = "state_ids", trueIDs = "true_ids", falseIDs = "false_ids", pTrue = "p_true"
                case overLimit = "over_limit"
            }
        }
        struct LoRA: Decodable {
            let yesIDs: [Int32], noIDs: [Int32]
            let cases: [LoRACase], extraCases: [LoRACase]
            enum CodingKeys: String, CodingKey { case yesIDs = "yes_ids", noIDs = "no_ids", cases, extraCases = "extra_cases" }
        }
        let judges: Judges
    }
    struct LoRACase: Decodable {
        let rowID: String, text: String, claim: String
        let promptIDs: [Int32]
        let pTrue: Double
        let overLimit: Bool?
        enum CodingKeys: String, CodingKey {
            case rowID = "row_id", text, claim, promptIDs = "prompt_ids", pTrue = "p_true", overLimit = "over_limit"
        }
    }

    static func vectors() throws -> Vectors {
        try JSONDecoder().decode(Vectors.self, from: Data(contentsOf: conformance.appendingPathComponent("fact_judge_models_v1.json")))
    }

    static func tokenizer() throws -> BonsaiTokenizer {
        try BonsaiTokenizer(url: conformance.appendingPathComponent("bonsai_tokenizer_v1.json"))
    }

    /// The candidate behind a case: the LoRA claim is the lab's
    /// `{"fields", "template"}` JSON, so it carries the template and fields
    /// both judges render from (the heads claim has spaced the template's `_`).
    static func candidate(_ loraClaim: String) throws -> FactJudgeCandidate {
        struct Claim: Decodable { let template: String; let fields: [String: String] }
        let claim = try JSONDecoder().decode(Claim.self, from: Data(loraClaim.utf8))
        return FactJudgeCandidate(template: claim.template, variant: nil, fields: claim.fields)
    }

    // slow: parses the real 11.4 MB vendored Bonsai tokenizer and checks both judges' rendering and token ids against every shared case.
    @Test("every case renders and tokenizes as the lab for both judges")
    func everyCaseRendersAndTokenizesAsTheLab() async throws {
        try await offPool {
            let vectors = try Self.vectors()
            let tokenizer = try Self.tokenizer()
            #expect(vectors.judges.heads.cases.count == 20)
            #expect(vectors.judges.lora.cases.count == 20)
            for (heads, lora) in zip(vectors.judges.heads.cases, vectors.judges.lora.cases) {
                #expect(heads.rowID == lora.rowID)
                let candidate = try Self.candidate(lora.claim)
                #expect(BonsaiJudgeText.loraClaim(candidate) == lora.claim, "\(lora.rowID)")
                #expect(BonsaiJudgeText.headsClaim(candidate) == heads.claim, "\(heads.rowID)")
                let ids = tokenizer.headsIDs(candidate, spanText: heads.text)
                #expect(ids[0] == heads.stateIDs, "\(heads.rowID) state")
                #expect(ids[1] == heads.trueIDs, "\(heads.rowID) true")
                #expect(ids[2] == heads.falseIDs, "\(heads.rowID) false")
                #expect(tokenizer.loraIDs(candidate, spanText: lora.text) == lora.promptIDs, "\(lora.rowID) prompt")
            }
            // The extra rows: an empty field (heads drops it, LoRA keeps it), control characters, a text over the limit.
            #expect(vectors.judges.heads.extraCases.count == 3)
            for (heads, lora) in zip(vectors.judges.heads.extraCases, vectors.judges.lora.extraCases) {
                let candidate = try Self.candidate(lora.claim)
                #expect(BonsaiJudgeText.loraClaim(candidate) == lora.claim, "\(lora.rowID)")
                #expect(BonsaiJudgeText.headsClaim(candidate) == heads.claim, "\(heads.rowID)")
                #expect(tokenizer.headsIDs(candidate, spanText: heads.text) == [heads.stateIDs, heads.trueIDs, heads.falseIDs], "\(heads.rowID)")
                #expect(tokenizer.loraIDs(candidate, spanText: lora.text) == lora.promptIDs, "\(lora.rowID) prompt")
            }
            #expect(vectors.judges.heads.extraCases.contains { $0.overLimit == true })
            #expect(vectors.judges.lora.extraCases.contains { $0.overLimit == true })
            let answers = try tokenizer.answerIDs()
            #expect(answers.yes == vectors.judges.lora.yesIDs)
            #expect(answers.no == vectors.judges.lora.noIDs)
        }
    }

    @Test("the texts follow the lab's rules on empty fields, Python whitespace and JSON escaping")
    func textRules() {
        let state = FactJudgeCandidate(template: "item_state", variant: "None", fields: ["subject": "Maya", "object": "", "action": "left"])
        #expect(BonsaiJudgeText.headsClaim(state) == "item state (action: left; subject: Maya)")
        #expect(BonsaiJudgeText.headsClaim(FactJudgeCandidate(template: "event", variant: nil, fields: [:])) == "event ()")
        let age = FactJudgeCandidate(template: "age", variant: nil, fields: ["value": "34"])
        #expect(BonsaiJudgeText.headsTexts(age, spanText: "\u{1C} Maya is 34.\n\u{3000}")
            == ["Maya is 34.\n\nThe text states this fact: age (value: 34)",
                "true: Yes. This is true: The text states this fact: age (value: 34)",
                "false: No. This is false: The text states this fact: age (value: 34)"])
        let issue = FactJudgeCandidate(template: "issue", variant: nil, fields: ["cue": "var[\"x\"]\\n\t\u{01}é", "action": ""])
        #expect(BonsaiJudgeText.loraClaim(issue)
            == "{\"fields\": {\"action\": \"\", \"cue\": \"var[\\\"x\\\"]\\\\n\\t\\u0001é\"}, \"template\": \"issue\"}")
        #expect(BonsaiJudgeText.loraClaim(FactJudgeCandidate(template: "event", variant: nil, fields: [:]))
            == "{\"fields\": {}, \"template\": \"event\"}")
    }

    // MARK: Safetensors reader

    /// A safetensors file over `tensors` (name, shape, values), laid out in order.
    static func safetensors(_ tensors: [(String, [Int], [Float])], header extra: [String: Any] = [:]) -> Data {
        var header: [String: Any] = extra
        var buffer = Data(), offset = 0
        for (name, shape, values) in tensors {
            header[name] = ["dtype": "F32", "shape": shape, "data_offsets": [offset, offset + values.count * 4]]
            for value in values { withUnsafeBytes(of: value.bitPattern.littleEndian) { buffer.append(contentsOf: $0) } }
            offset += values.count * 4
        }
        let json = try! JSONSerialization.data(withJSONObject: header)
        var data = Data()
        withUnsafeBytes(of: UInt64(json.count).littleEndian) { data.append(contentsOf: $0) }
        return data + json + buffer
    }
}
