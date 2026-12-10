import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import Foundation

extension BonsaiJudgeConformanceTests {
    static let digest = "c4236ef2b29fcc514254f2f9c27210b20ab6f59720475dd5e1b7cc84f5d9c4bf"
    static let headsFiles: [(String, Data)] = [("bonsai-base.aimodel/main.mlirb", Data("base".utf8)),
        ("heads.aimodel/main.mlirb", Data("heads".utf8)), ("tokenizer.json", Data("{}".utf8))]
    static func headsManifest() -> [String: Any] {
        ["schema_version": 2, "architecture": "bonsai-heads-v1", "runtime": "coreai",
         "prompt_format": "bonsai-heads-claim-v1", "template_sha256": digest,
         "files": ["base": "bonsai-base.aimodel", "heads": "heads.aimodel", "tokenizer": "tokenizer.json"], "max_tokens": 1024]
    }

    /// A package directory with `files` and a manifest built from `manifest`
    /// over them, `files_sha256` covering every file.
    static func package(_ files: [(String, Data)], _ manifest: [String: Any]) throws -> URL {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("bonsai-judge-\(UUID().uuidString)")
        var pins: [String: String] = [:]
        for (path, bytes) in files {
            let url = root.appendingPathComponent(path)
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try bytes.write(to: url)
            pins[path] = SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined()
        }
        var manifest = manifest
        manifest["files_sha256"] = pins
        try JSONSerialization.data(withJSONObject: manifest).write(to: root.appendingPathComponent(FactJudgePackage.manifestName))
        return root
    }

    static func refusal(_ files: [(String, Data)], _ manifest: [String: Any]) throws -> String {
        let root = try package(files, manifest)
        defer { try? FileManager.default.removeItem(at: root) }
        do {
            _ = try FactJudgePackage(directory: root, templateSHA256: digest)
            return "loaded"
        } catch FactExtractionError.invalidRequest(let reason) {
            return reason
        }
    }

    #if os(macOS) && canImport(CoreAI)
    static func write(_ data: Data, in root: URL, _ name: String) throws -> URL {
        let url = root.appendingPathComponent(name)
        try data.write(to: url)
        return url
    }
    #endif
}
