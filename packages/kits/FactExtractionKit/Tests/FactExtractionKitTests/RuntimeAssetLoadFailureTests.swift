import CryptoKit
import Foundation
import Testing
import FactExtractionKit
import FactExtractionKitProviders
import ModelRuntimeKit

@Suite struct RuntimeAssetLoadFailureTests {
    @Test func invalidGliclassTokenizerIsAssetMismatch() throws {
        let directory = try Self.memberPackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        let tokenizer = directory.appendingPathComponent("tokenizer.json")
        try Data("{}".utf8).write(to: tokenizer)
        #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try GliclassPromptEncoder(tokenizerURL: tokenizer)
        }
    }

    // CoreAIArcticSelectorFactory exists only on macOS with CoreAI; the GLiClass gate above runs everywhere.
    #if os(macOS) && canImport(CoreAI)
    @Test func invalidArcticStandaloneManifestIsAssetMismatch() async throws {
        let directory = try Self.standalonePackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        try Data("{}".utf8).write(to: directory.appendingPathComponent("selector_manifest.json"))
        let descriptor = try Self.descriptor(directory, member: false)
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    @Test func invalidArcticMemberManifestIsAssetMismatch() async throws {
        let directory = try Self.memberPackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        try Data("{}".utf8).write(to: directory.appendingPathComponent("member_manifest.json"))
        let descriptor = try Self.descriptor(directory, member: true)
        #expect(throws: FactExtractionError.invalidRequest("invalid Arctic finder member")) {
            _ = try ArcticMemberManifest(directory: directory)
        }
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    @Test func invalidArcticTemplateLibraryIsAssetMismatch() async throws {
        let directory = try Self.standalonePackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        _ = try ArcticSelectorManifest(directory: directory)
        // Corrupt bytes after establishing a valid manifest/library; the descriptor
        // below covers the corrupted bytes, so only the nested library digest fails.
        try Data("{}".utf8).write(to: directory.appendingPathComponent("templates/age.json"))
        let descriptor = try Self.descriptor(directory, member: false)
        #expect(throws: FactExtractionError.invalidRequest("selector template hash differs")) {
            _ = try ArcticSelectorManifest(directory: directory)
        }
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    @Test func invalidArcticVocabularyIsAssetMismatch() async throws {
        let directory = try Self.memberPackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        _ = try ArcticMemberManifest(directory: directory)
        try Data("ordinary\n".utf8).write(to: directory.appendingPathComponent("vocab.txt"))
        let descriptor = try Self.descriptor(directory, member: true)
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    @Test func invalidArcticTemplateDirectoryMissingIsAssetMismatch() async throws {
        let directory = try Self.standalonePackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        let descriptor = try Self.descriptor(directory, member: false)
        try FileManager.default.removeItem(at: directory.appendingPathComponent("templates"))
        #expect(throws: RuntimeFailure.assetMismatch) {
            try descriptor.validateAssetCoverage(roots: [directory.appendingPathComponent("selector.aimodel"),
                directory.appendingPathComponent("vocab.txt"), directory.appendingPathComponent("selector_manifest.json"),
                directory.appendingPathComponent("templates")])
        }
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    @Test func invalidArcticTemplateDirectoryNotADirectoryIsAssetMismatch() async throws {
        let directory = try Self.standalonePackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        let descriptor = try Self.descriptor(directory, member: false)
        try FileManager.default.removeItem(at: directory.appendingPathComponent("templates"))
        try Data("not a directory".utf8).write(to: directory.appendingPathComponent("templates"))
        #expect(throws: RuntimeFailure.assetMismatch) {
            try descriptor.validateAssetCoverage(roots: [directory.appendingPathComponent("selector.aimodel"),
                directory.appendingPathComponent("vocab.txt"), directory.appendingPathComponent("selector_manifest.json"),
                directory.appendingPathComponent("templates")])
        }
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    /// The tokenizer files a member folder holds: both are refused, and a tokenizer.json must be the
    /// pinned XLM-R Unigram one, so a BERT WordPiece tokenizer.json is refused too. A folder with
    /// neither file is refused by `File.present(in:)` before coverage is checked; `ArcticMemberTokenizerTests`
    /// proves the neither case on it.
    @Test(arguments: [["vocab.txt", "tokenizer.json"], ["tokenizer.json"]])
    func arcticMemberTokenizerFileIsAssetMismatch(files: [String]) async throws {
        let directory = try Self.memberPackage()
        defer { try? FileManager.default.removeItem(at: directory) }
        try FileManager.default.removeItem(at: directory.appendingPathComponent("vocab.txt"))
        let contents = ["vocab.txt": "[PAD]\n[UNK]\n[CLS]\n[SEP]\n",
                        "tokenizer.json": #"{"version":"1.0","added_tokens":[],"normalizer":{"type":"BertNormalizer"},"pre_tokenizer":{"type":"BertPreTokenizer"},"model":{"type":"WordPiece","unk_token":"[UNK]","max_input_chars_per_word":100,"vocab":{"[PAD]":0,"[UNK]":1,"[CLS]":2,"[SEP]":3}}}"#]
        for name in files { try Data(try #require(contents[name]).utf8).write(to: directory.appendingPathComponent(name)) }
        let descriptor = try Self.descriptor(directory, member: true)
        await #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
        }
    }

    private static func standalonePackage() throws -> URL {
        let directory = try ArcticSelectorPolicyConformanceTests.arcticPackage(extra: [:]).resolvingSymlinksInPath()
        try modelAndVocabulary(directory)
        return directory
    }
    #endif

    private static func memberPackage() throws -> URL {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("runtime-assets-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        try modelAndVocabulary(directory)
        let manifest = #"{"schema_version":1,"architecture":"arctic-finder-member-v1","heads":{"categories":{"kind":"multilabel","labels":["age"]}},"head_hidden_size":1,"temperature":1}"#
        try Data(manifest.utf8).write(to: directory.appendingPathComponent("member_manifest.json"))
        return directory
    }

    private static func modelAndVocabulary(_ directory: URL) throws {
        // Asset parsing must reject the input before CoreAI tries to compile this dummy model.
        try Data("dummy model".utf8).write(to: directory.appendingPathComponent("selector.aimodel"))
        try Data("[PAD]\n[UNK]\n[CLS]\n[SEP]\n".utf8).write(to: directory.appendingPathComponent("vocab.txt"))
    }

    #if os(macOS) && canImport(CoreAI)
    private static func descriptor(_ directory: URL, member: Bool) throws -> ModelPackageDescriptor {
        let tokenizers = ["vocab.txt", "tokenizer.json"].filter {
            FileManager.default.fileExists(atPath: directory.appendingPathComponent($0).path)
        }
        let names = ["selector.aimodel"] + tokenizers + (member
            ? ["member_manifest.json"] : ["selector_manifest.json", "templates/age.json"])
        // Match Foundation's directory enumeration spelling (/private/var on macOS).
        let templateFiles = FileManager.default.enumerator(at: directory.appendingPathComponent("templates"),
            includingPropertiesForKeys: nil)?.allObjects.compactMap { $0 as? URL } ?? []
        let assets = try names.map { name in
            let url = name == "templates/age.json"
                ? try #require(templateFiles.first { $0.lastPathComponent == "age.json" })
                : directory.appendingPathComponent(name)
            let bytes = try Data(contentsOf: url)
            return ModelAsset(name: name, path: url.path,
                sha256: SHA256.hash(data: bytes).map { String(format: "%02x", $0) }.joined(), bytes: Int64(bytes.count))
        }
        let descriptor = ModelPackageDescriptor(packageID: "fixture", checkpointRevision: "fixture", assets: assets,
            tokenizerHash: "", architecture: member ? "arctic-finder-member-coreai" : "arctic-template-selector-coreai",
            precision: "fp16", backendABI: member ? "arctic-finder-member-v1" : "arctic-cls-multihead-v1",
            adapterVersion: "fixture", supportedTaskKinds: ["classification"], languages: ["en"],
            inputLimit: 1024, outputLimit: 0, installedBytes: assets.reduce(0) { $0 + $1.bytes }, estimatedPeakBytes: 1024)
        var roots = ["selector.aimodel"] + tokenizers
        roots += member ? ["member_manifest.json"] : ["selector_manifest.json", "templates"]
        try descriptor.validateAssetCoverage(roots: roots.map { directory.appendingPathComponent($0) })
        return descriptor
    }
    #endif
}
