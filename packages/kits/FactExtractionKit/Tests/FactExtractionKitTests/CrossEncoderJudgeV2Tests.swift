import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import Foundation
import Testing

@Suite struct CrossEncoderJudgeV2Tests {
    @Test(arguments: [
        ("四。終わり", ["四。", "終わり"]), ("甲。　乙", ["甲。", "乙"]),
        ("a。。b", ["a。", "。", "b"]), ("x．y", ["x．y"]),
        ("問？答！済；了", ["問？", "答！", "済；", "了"]), ("a.b", ["a.b"])
    ]) func v2SentenceExamples(text: String, expected: [String]) {
        #expect(CrossEncoderJudgeText.splitSentences(text, format: .chunkmaxV2) == expected)
    }

    @Test func v1SentenceFormatIsUnchanged() {
        #expect(CrossEncoderJudgeText.splitSentences("四。終わり", format: .chunkmaxV1) == ["四。終わり"])
    }

    static let digest = "c4236ef2b29fcc514254f2f9c27210b20ab6f59720475dd5e1b7cc84f5d9c4bf"
    static func hash(_ data: Data) -> String { SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined() }
    static var manifest: [String: Any] {
        let modelHash = hash(Data("dummy".utf8))
        let fingerprint = hash(Data("main.mlirb\0\(modelHash)\n".utf8))
        return ["schema_version": 2, "architecture": "cross-encoder-judge-v2", "runtime": "coreai",
                "prompt_format": "cross-encoder-nli-chunkmax-v2", "template_sha256": digest,
                "files": ["model": "model.aimodel", "tokenizer": "tokenizer.json"], "max_tokens": 512,
                "scores_columns": 3, "labels": 3, "support_index": 2, "rungs": [64, 128, 256, 512],
                "asset_sha256": fingerprint,
                "files_sha256": ["model.aimodel/main.mlirb": modelHash, "tokenizer.json": hash(Data(CrossEncoderJudgeTestSupport.tokenizer.utf8))]]
    }
    /// A fp16 package's manifest (32 score columns, support at 0, started on the neural engine), with each of
    /// `extraFiles` (path → text) pinned in `files_sha256`.
    static func fp16Manifest(pinning extraFiles: [String: String]) throws -> [String: Any] {
        var fp16 = manifest
        fp16["scores_columns"] = 32; fp16["support_index"] = 0; fp16["start_chip"] = "neural_engine"
        var pins = try #require(fp16["files_sha256"] as? [String: String])
        for (path, text) in extraFiles { pins[path] = hash(Data(text.utf8)) }
        fp16["files_sha256"] = pins
        return fp16
    }
    /// Writes the package folder `manifest` describes, its model, tokenizer and `extraFiles` (path → text)
    /// beside it, and returns the folder; the caller deletes it.
    static func writePackage(_ manifest: [String: Any], rawToken: String? = nil, extraFiles: [String: String] = [:]) throws -> URL {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root.appendingPathComponent("model.aimodel"), withIntermediateDirectories: true)
        try Data("dummy".utf8).write(to: root.appendingPathComponent("model.aimodel/main.mlirb"))
        try Data(CrossEncoderJudgeTestSupport.tokenizer.utf8).write(to: root.appendingPathComponent("tokenizer.json"))
        for (path, text) in extraFiles { try Data(text.utf8).write(to: root.appendingPathComponent(path)) }
        var json = String(decoding: try JSONSerialization.data(withJSONObject: manifest), as: UTF8.self)
        if let rawToken { json = json.replacingOccurrences(of: "\"FLOAT_TOKEN\"", with: rawToken) }
        try Data(json.utf8).write(to: root.appendingPathComponent(FactJudgePackage.manifestName))
        return root
    }
    static func result(_ manifest: [String: Any], rawToken: String? = nil) throws -> String {
        let root = try writePackage(manifest, rawToken: rawToken)
        defer { try? FileManager.default.removeItem(at: root) }
        do {
            _ = try FactJudgePackage(directory: root, templateSHA256: digest)
            return "loaded"
        } catch FactExtractionError.invalidRequest(let reason) { return reason }
    }
    static func changed(_ key: String, _ value: Any?) -> [String: Any] {
        var manifest = manifest
        manifest[key] = value
        return manifest
    }

    @Test func formatAndRuntimeTable() throws {
        var v1 = Self.manifest
        v1["architecture"] = "cross-encoder-judge-v1"
        v1["prompt_format"] = "cross-encoder-nli-chunkmax-v1"
        #expect(try Self.result(v1) == "loaded")
        v1["prompt_format"] = "cross-encoder-nli-chunkmax-v2"
        #expect(try Self.result(v1) == "judge prompt_format is not the architecture's own")
        #expect(try Self.result(Self.manifest) == "loaded")
        #expect(try Self.result(Self.changed("prompt_format", "cross-encoder-nli-chunkmax-v1")) == "judge prompt_format is not the architecture's own")
        var onnx = Self.changed("runtime", "onnx")
        onnx["prompt_format"] = "wrong"
        #expect(try Self.result(onnx) == "judge package is for the onnx runtime; this port runs coreai")
        #expect(try Self.result(Self.changed("runtime", "candle")) == "judge package is for the candle runtime; this port runs coreai")
        #expect(try Self.result(Self.changed("runtime", "other")) == "unsupported judge runtime")
        #expect(try Self.result(Self.changed("runtime", nil)) == "judge package names no runtime")
        var bonsai = BonsaiJudgeConformanceTests.headsManifest()
        bonsai["runtime"] = "onnx"
        #expect(try BonsaiJudgeConformanceTests.refusal(BonsaiJudgeConformanceTests.headsFiles, bonsai) == "judge package is for the onnx runtime; this port runs coreai")
    }

    @Test func manifestFieldEdges() throws {
        let scores = "judge manifest scores_columns must be a positive integer"
        let labels = "judge manifest labels must be an integer from 1 to scores_columns"
        let support = "judge manifest support_index must be an integer below labels"
        let rungs = "judge manifest rungs must be ascending positive integers ending at max_tokens"
        let asset = "judge manifest asset_sha256 does not match the model asset"
        let cases: [(String, Any?, String)] = [
            ("scores_columns", nil, scores), ("scores_columns", 0, scores),
            ("labels", nil, labels), ("labels", 0, labels), ("labels", 4, labels),
            ("support_index", nil, support), ("support_index", 3, support),
            ("rungs", nil, rungs), ("rungs", [], rungs), ("rungs", [0, 512], rungs),
            ("rungs", [128, 64, 512], rungs), ("rungs", [64, 64, 512], rungs), ("rungs", [64, 256], rungs),
            ("asset_sha256", nil, asset), ("asset_sha256", String(repeating: "0", count: 64), asset)
        ]
        for (key, value, expected) in cases { #expect(try Self.result(Self.changed(key, value)) == expected, "\(key): \(String(describing: value))") }
        #expect(try Self.result(Self.manifest) == "loaded")
        var one = Self.changed("labels", 1); one["support_index"] = 0
        #expect(try Self.result(one) == "loaded")
        var different = Self.manifest
        let fingerprint = try #require(different["asset_sha256"] as? String)
        different["asset_sha256"] = (fingerprint.first == "0" ? "1" : "0") + fingerprint.dropFirst()
        #expect(try Self.result(different) == asset)
    }

    @Test func v1JudgePadsToMaximum() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: root) }
        let url = root.appendingPathComponent("tokenizer.json")
        try Data(CrossEncoderJudgeTestSupport.tokenizer.utf8).write(to: url)
        let scorer = CrossEncoderJudgeTestSupport.Scorer()
        let judge = CrossEncoderJudge(tokenizer: try CrossEncoderTokenizer(url: url), scorer: scorer, maxTokens: 512)
        _ = try await judge.score(FactJudgeCandidate(template: "event", variant: nil, fields: [:]), spanText: "a")
        let call = try #require(await scorer.recorded().first)
        let real = call.1.filter { $0 == 1 }.count
        #expect(call.0.count == 512)
        #expect(call.1 == Array(repeating: Float(1), count: real) + Array(repeating: Float(0), count: 512 - real))
        #expect(call.0.suffix(512 - real).allSatisfy { $0 == 0 })
    }

    @Test func integerFieldsRejectFloatTokens() throws {
        let fields = [("labels", "judge manifest labels must be an integer from 1 to scores_columns"),
                      ("scores_columns", "judge manifest scores_columns must be a positive integer"),
                      ("support_index", "judge manifest support_index must be an integer below labels"),
                      ("rungs", "judge manifest rungs must be ascending positive integers ending at max_tokens")]
        for (field, expected) in fields {
            for token in ["3.0", "1e1"] {
                let value: Any = field == "rungs" ? ["FLOAT_TOKEN", 512] as [Any] : "FLOAT_TOKEN"
                #expect(try Self.result(Self.changed(field, value), rawToken: token) == expected, "\(field): \(token)")
            }
        }
    }

    static let ids32 = GraphInput(shape: [1, 64], scalar: .int32)
    static let plane16 = GraphInput(shape: [1, 64], scalar: .float16)
    @Test(arguments: [
        (["input_ids": ids32], CrossEncoderV2IDForm.inputIDs),
        (["input_hi": plane16, "input_lo": plane16], .hiLo),
        (["input_ids": plane16], nil),
        (["input_ids": GraphInput(shape: [1, 128], scalar: .int32)], nil),
        (["input_ids": GraphInput(shape: [64], scalar: .int32)], nil),
        (["input_hi": plane16], nil),
        (["input_hi": ids32, "input_lo": ids32], nil),
        (["input_hi": GraphInput(shape: [1, 128], scalar: .float16), "input_lo": GraphInput(shape: [1, 128], scalar: .float16)], nil),
        (["input_hi": plane16, "input_lo": plane16, "input_ids": ids32], nil),
        (["input_ids": ids32, "token_type_ids": ids32], nil),
        (["input_ids": GraphInput(shape: [1, 64], scalar: .int16)], nil)
    ] as [([String: GraphInput], CrossEncoderV2IDForm?)]) func idFormDetection(inputs: [String: GraphInput], expected: CrossEncoderV2IDForm?) {
        #expect(CrossEncoderV2IDForm.detect(inputs, length: 64) == expected)
    }

    /// nil planes: the ids are refused.
    @Test(arguments: [
        ([0, 255, 256, 128_000, 524_287], [0, 0, 1, 500, 2047], [0, 255, 0, 0, 255]),
        ([-1], nil, nil), ([524_288], nil, nil)
    ] as [([Int32], [Float16]?, [Float16]?)]) func hiLoPlanes(ids: [Int32], hi: [Float16]?, lo: [Float16]?) throws {
        guard let hi, let lo else {
            #expect(throws: FactExtractionError.inferenceFailed("cross-encoder judge token id is outside 0...524_287, the hi/lo form's range")) {
                try CrossEncoderV2IDForm.planes(ids)
            }
            return
        }
        let planes = try CrossEncoderV2IDForm.planes(ids)
        #expect(planes.hi == hi)
        #expect(planes.lo == lo)
    }

    @Test func fp16ManifestLoadsWithTheStageOff() throws {
        let extras = ["reference_vectors.json": "{\"vectors\":[]}", "package_receipt.json": "{\"receipt\":1}"]
        let root = try Self.writePackage(Self.fp16Manifest(pinning: extras), extraFiles: extras)
        defer { try? FileManager.default.removeItem(at: root) }
        let package = try FactJudgePackage(directory: root, templateSHA256: Self.digest)
        #expect(package.architecture == "cross-encoder-judge-v2")
        #expect(package.defaults.judgeSwitch == nil)
    }
}
