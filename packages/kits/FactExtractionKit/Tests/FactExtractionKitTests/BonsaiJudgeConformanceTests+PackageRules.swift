import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import FactExtractionKitTestSupport
import Foundation
import Testing

extension BonsaiJudgeConformanceTests {
    // MARK: Package rules

    @Test("a Bonsai package for another runtime or with bad fields is refused with its reason")
    func bonsaiPackageRefusals() throws {
        func with(_ key: String, _ value: Any?) -> [String: Any] {
            var manifest = Self.headsManifest()
            manifest[key] = value
            return manifest
        }
        let files = { (base: String) in ["base": base, "heads": "heads.aimodel", "tokenizer": "tokenizer.json"] }
        let cases: [([String: Any], String)] = [
            (with("runtime", "candle"), "judge package is for the candle runtime; this port runs coreai"),
            (with("runtime", "mlx"), "unsupported judge runtime"),
            (with("runtime", nil), "judge package names no runtime"),
            (with("architecture", "laya-judge-v1"), "unsupported judge architecture"),
            (with("prompt_format", "bonsai-lora-chat-v1"), "judge prompt_format is not the architecture's own"),
            (with("prompt_format", ""), "judge prompt_format is empty"),
            (with("files", nil), "judge package names no files"),
            (with("files", ["base": "bonsai-base.aimodel", "tokenizer": "tokenizer.json"]), "judge files name the wrong roles"),
            (with("files", files("bonsai-base.aimodel").merging(["adapter": "x"]) { a, _ in a }), "judge files name the wrong roles"),
            (with("files", files("../bonsai-base.aimodel")), "judge files name an invalid path"),
            (with("files", files("/bonsai-base.aimodel")), "judge files name an invalid path"),
            (with("files", files("./bonsai-base.aimodel")), "judge files name an invalid path"),
            (with("files", files("other.aimodel")), "judge files name a file files_sha256 does not pin"),
            // An asset role names a directory: a pinned file there is not an asset.
            (with("files", files("tokenizer.json")), "judge files name a file files_sha256 does not pin"),
            (with("template_sha256", "another-library"), "judge template_sha256 differs from the selector library digest"),
            (with("max_tokens", nil), "judge package names no max_tokens"),
            (with("max_tokens", 0), "judge max_tokens is outside 1...2047"),
            (with("max_tokens", 2048), "judge max_tokens is outside 1...2047"),
            (with("max_tokens", -1), "judge max_tokens is outside 1...2047"),
            (with("max_tokens", 10.5), "judge manifest is invalid"),
            // `schema_version` reads by the same rule in both ports: a negative or
            // over-range integer is an unsupported version (a float token below).
            (with("schema_version", -1), "unsupported judge manifest schema_version"),
            (with("schema_version", 4_294_967_298), "unsupported judge manifest schema_version"),
        ]
        for (manifest, reason) in cases {
            #expect(try Self.refusal(Self.headsFiles, manifest) == reason, "\(manifest)")
        }
        // An integral float (`1024.0`) is not an integer literal: refused in both ports. JSONSerialization
        // would write 1024.0 as 1024, so this manifest's bytes are written as text.
        let floatRoot = try Self.package(Self.headsFiles, Self.headsManifest())
        defer { try? FileManager.default.removeItem(at: floatRoot) }
        var floatManifest = Self.headsManifest()
        floatManifest["max_tokens"] = nil
        floatManifest["files_sha256"] = Dictionary(uniqueKeysWithValues: Self.headsFiles.map {
            ($0.0, SHA256.hash(data: $0.1).map { String(format: "%02x", $0) }.joined()) })
        var text = String(decoding: try JSONSerialization.data(withJSONObject: floatManifest), as: UTF8.self)
        text.removeLast()
        try Data((text + #","max_tokens":1024.0}"#).utf8).write(to: floatRoot.appendingPathComponent(FactJudgePackage.manifestName))
        #expect(throws: FactExtractionError.invalidRequest("judge manifest is invalid")) {
            _ = try FactJudgePackage(directory: floatRoot, templateSHA256: Self.digest)
        }
        // The same for `schema_version` written as 2.0.
        var schemaManifest = floatManifest
        schemaManifest["schema_version"] = nil
        schemaManifest["max_tokens"] = 1024
        var schemaText = String(decoding: try JSONSerialization.data(withJSONObject: schemaManifest), as: UTF8.self)
        schemaText.removeLast()
        try Data((schemaText + #","schema_version":2.0}"#).utf8).write(to: floatRoot.appendingPathComponent(FactJudgePackage.manifestName))
        #expect(throws: FactExtractionError.invalidRequest("judge manifest is invalid")) {
            _ = try FactJudgePackage(directory: floatRoot, templateSHA256: Self.digest)
        }
        // A LoRA package names an adapter and answer rows, not heads.
        var lora = Self.headsManifest()
        lora["architecture"] = "bonsai-lora-v1"
        lora["prompt_format"] = "bonsai-lora-chat-v1"
        #expect(try Self.refusal(Self.headsFiles, lora) == "judge files name the wrong roles")
        // The stub takes no runtime, files or max_tokens.
        for (key, value) in [("runtime", "coreai" as Any), ("max_tokens", 1024 as Any)] {
            var stub: [String: Any] = ["schema_version": 2, "architecture": "stub-judge-v1",
                                       "prompt_format": "judge-prompt-v1", "template_sha256": Self.digest]
            stub[key] = value
            #expect(try Self.refusal([("stub_judge_table.json", Data(#"{"default_confidence": 0.5, "entries": []}"#.utf8))], stub)
                == "the stub judge takes no runtime, files or max_tokens")
        }
    }

    @Test("a valid Bonsai manifest over a tokenizer that is not one is refused when the package loads")
    func invalidTokenizerRefused() throws {
        #expect(try Self.refusal(Self.headsFiles, Self.headsManifest()) == "bonsai judge tokenizer is invalid")
        // A tokenizer an author wrote to break the loader: an id outside Int32, a negative id, and
        // two tokens sharing one id. Each refuses the package; none may trap the process.
        for vocab in [#"{"a":3000000000}"#, #"{"a":-1}"#, #"{"a":0,"b":0}"#] {
            let files = Self.headsFiles.map { $0.0 == "tokenizer.json" ? ($0.0, Data(#"{"model":{"vocab":\#(vocab),"merges":[]}}"#.utf8)) : $0 }
            #expect(try Self.refusal(files, Self.headsManifest()) == "bonsai judge tokenizer is invalid", "\(vocab)")
        }
    }

    #if os(macOS) && canImport(CoreAI)
    // slow: checks both judge families and the exact token-limit boundary with three parses of the fixed 11.4 MB tokenizer: the package, the shared test tokenizer, and the public LoRA initializer.
    @Test("a text over the package's max_tokens is refused with the shared reason before any model loads")
    func overLimitTextRefusedBeforeLoad() async throws {
        try await offPool {
            // The package's assets are stand-in bytes, so reaching the model would fail with another reason.
            let tokenizer = Self.conformance.appendingPathComponent("bonsai_tokenizer_v1.json")
            let row = try Self.vectors().judges.lora.extraCases.first { $0.overLimit == true }!
            let heads = try Self.vectors().judges.heads.extraCases.first { $0.overLimit == true }!
            let candidate = try Self.candidate(row.claim)
            let root = try Self.package(Self.headsFiles.map { $0.0 == "tokenizer.json" ? ($0.0, try! Data(contentsOf: tokenizer)) : $0 },
                                        Self.headsManifest())
            defer { try? FileManager.default.removeItem(at: root) }
            let package = try FactJudgePackage(directory: root, templateSHA256: Self.digest)
            await #expect(throws: FactExtractionError.inferenceFailed(BonsaiJudgeText.lengthRefusal(tokens: heads.stateIDs.count, maxTokens: 1024)!)) {
                _ = try await package.judge.judge(candidate, spanText: heads.text, source: .localOnly)
            }
            let parsedTokenizer = try BonsaiTokenizer(url: tokenizer)
            let answers = try parsedTokenizer.answerIDs()
            let rows = Self.safetensors((answers.yes + answers.no)
                .map { ("token.\($0)", [2], [0, 0]) })
            let adapter = Self.safetensors([("layers.0.mlp.up_proj.a", [8, 2], Array(repeating: 0, count: 16)),
                                            ("layers.0.mlp.up_proj.b", [2, 8], Array(repeating: 0, count: 16))])
            let lora = try CoreAIBonsaiLoRAJudge(base: root.appendingPathComponent("bonsai-base.aimodel"),
                adapter: try Self.write(adapter, in: root, "adapter.safetensors"), answerRows: try Self.write(rows, in: root, "answer_rows.safetensors"),
                tokenizer: root.appendingPathComponent("tokenizer.json"), maxTokens: 1024)
            await #expect(throws: FactExtractionError.inferenceFailed(BonsaiJudgeText.lengthRefusal(tokens: row.promptIDs.count, maxTokens: 1024)!)) {
                _ = try await lora.score(candidate, spanText: row.text)
            }
            // A prompt of exactly max_tokens passes the check and reaches the asset, which is stand-in bytes,
            // so the judge fails with another error, never the length refusal.
            let exact = try CoreAIBonsaiLoRAJudge(base: root.appendingPathComponent("bonsai-base.aimodel"),
                adapter: root.appendingPathComponent("adapter.safetensors"), answerRows: root.appendingPathComponent("answer_rows.safetensors"),
                tokenizer: parsedTokenizer, maxTokens: row.promptIDs.count)
            do {
                _ = try await exact.score(candidate, spanText: row.text)
                Issue.record("a stand-in asset scored")
            } catch FactExtractionError.inferenceFailed(let reason) {
                #expect(!reason.contains("over the package's max_tokens"), "\(reason)")
            } catch {}
            // A judge built directly takes max_tokens in 1...2047, as Rust's does.
            for bad in [0, 2048] {
                #expect(throws: FactExtractionError.invalidRequest("bonsai judge: max_tokens \(bad) is outside 1..=2047")) {
                    _ = try CoreAIBonsaiHeadsJudge(base: root, heads: root, tokenizer: root.appendingPathComponent("tokenizer.json"), maxTokens: bad)
                }
                #expect(throws: FactExtractionError.invalidRequest("bonsai judge: max_tokens \(bad) is outside 1..=2047")) {
                    _ = try CoreAIBonsaiLoRAJudge(base: root, adapter: root.appendingPathComponent("adapter.safetensors"),
                        answerRows: root.appendingPathComponent("answer_rows.safetensors"),
                        tokenizer: root.appendingPathComponent("tokenizer.json"), maxTokens: bad)
                }
            }
        }
    }
    #endif

    @Test("the shared length refusal")
    func lengthRefusalReason() {
        #expect(BonsaiJudgeText.lengthRefusal(tokens: 1024, maxTokens: 1024) == nil)
        #expect(BonsaiJudgeText.lengthRefusal(tokens: 1100, maxTokens: 1024) == "bonsai judge: text is 1100 tokens, over the package's max_tokens 1024")
    }
}
