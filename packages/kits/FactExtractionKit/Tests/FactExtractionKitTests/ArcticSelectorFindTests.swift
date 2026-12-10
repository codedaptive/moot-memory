import Foundation
import Testing
import FactExtractionKit
import FactExtractionKitProviders
import CorpusKitProviders
import ModelRuntimeKit

private actor SelectorBackend: ModelRuntimeBackend, ModelRuntimeBackendFactory {
    enum Answer { case scores, incomplete, invalid, failure }
    var answer: Answer = .scores
    var request: ClassificationRequest?
    func set(_ answer: Answer) { self.answer = answer }
    func load(descriptor: ModelPackageDescriptor) async throws -> any ModelRuntimeBackend { self }
    func classify(_ request: ClassificationRequest) async throws -> RuntimeClassification {
        self.request = request
        if case .failure = answer { throw RuntimeFailure.unavailableBackend }
        let values: [Double] = if case .invalid = answer { [1.1, 0.8, 0.4] } else { [0.7, 0.8, 0.4] }
        let scores = zip(request.labels, values).map { RuntimeScore(labelID: $0.0.id, value: $0.1) }
        let truncated: Bool = if case .incomplete = answer { true } else { false }
        return RuntimeClassification(requestID: request.requestID, scores: scores, coveredLabels: scores.count, truncated: truncated)
    }
    func generate(_ request: StructuredGenerationRequest) async throws -> RuntimeGeneration { throw RuntimeFailure.unsupportedPackage }
    func cancel(requestID: UUID) async {}
    func observedMemory(now: Date) async -> RuntimeMemorySample { .init(residentBytes: nil, workerBytes: nil, sampledAt: now) }
    func unload() async {}
}

@Suite struct ArcticSelectorFindTests {
    private func fixture() throws -> (root: URL, descriptor: ModelPackageDescriptor, backend: SelectorBackend,
                                       manager: ModelRuntimeManager, selector: RuntimeArcticFactSelector) {
        let root = try ArcticSelectorPolicyConformanceTests.arcticPackage(extra: [
            "head_order": ["categories", "variant__age"],
            "heads": ["categories": ["kind": "multilabel", "labels": ["age"]],
                      "variant__age": ["kind": "multilabel", "labels": ["adult", "child"]]]
        ])
        try Data("[PAD]\n[UNK]\n[CLS]\n[SEP]\nhello\n".utf8).write(to: root.appendingPathComponent("vocab.txt"))
        let draft = ModelPackageDescriptor(packageID: "", checkpointRevision: "r1", assets: [], tokenizerHash: "",
            architecture: "stub", precision: "fp32", backendABI: "stub-v1", adapterVersion: "1",
            supportedTaskKinds: ["classification"], languages: ["en"], inputLimit: 65536, outputLimit: 0,
            installedBytes: 0, estimatedPeakBytes: 1)
        let descriptor = ModelPackageDescriptor(packageID: try draft.derivedPackageID(), checkpointRevision: draft.checkpointRevision,
            assets: [], tokenizerHash: draft.tokenizerHash, architecture: draft.architecture, precision: draft.precision,
            backendABI: draft.backendABI, adapterVersion: draft.adapterVersion, supportedTaskKinds: draft.supportedTaskKinds,
            languages: draft.languages, inputLimit: draft.inputLimit, outputLimit: draft.outputLimit,
            installedBytes: draft.installedBytes, estimatedPeakBytes: draft.estimatedPeakBytes)
        let backend = SelectorBackend()
        let manager = ModelRuntimeManager(limitBytes: 1 << 30, hostPolicy: .inline, factory: backend)
        let selector = try RuntimeArcticFactSelector(directory: root, descriptor: descriptor, manager: manager)
        return (root, descriptor, backend, manager, selector)
    }

    /// The standalone selector accepts 512 ids, `[CLS]` and `[SEP]` included, and refuses 513 before registering the package.
    @Test(arguments: [
        (word: "hello", repetitions: 510, suffix: "", ids: 512, accepted: true),
        (word: "hello", repetitions: 511, suffix: "", ids: 513, accepted: false),
        (word: "[SEP]", repetitions: 170, suffix: "", ids: 512, accepted: true),
        (word: "[SEP]", repetitions: 170, suffix: " hello", ids: 513, accepted: false),
    ])
    func standaloneSelectorFindRefusesOver512Tokens(row: (word: String, repetitions: Int, suffix: String, ids: Int, accepted: Bool)) async throws {
        let (root, descriptor, _, manager, selector) = try fixture()
        defer { try? FileManager.default.removeItem(at: root) }
        let text = Array(repeating: row.word, count: row.repetitions).joined(separator: " ") + row.suffix
        let tokenizer = try WordPieceTokenizer(contentsOf: root.appendingPathComponent("vocab.txt"), vocabID: "selector-test", maxTokens: Int.max)
        #expect(tokenizer.tokenize(text).count == row.ids)
        if row.accepted {
            #expect(try await selector.find(text: text) == [FactTemplateFinding(template: "age", variant: "adult", confidence: 0.7)])
        } else {
            await #expect(throws: FactExtractionError.invalidRequest("selector source exceeds 512 tokens")) {
                _ = try await selector.find(text: text)
            }
            await #expect(throws: RuntimeFailure.unsupportedPackage) {
                try await manager.setPaused(false, packageID: descriptor.packageID)
            }
        }
    }

    /// The standalone selector routes ordered scores, refuses invalid responses and releases failed leases.
    @Test func standaloneSelectorFindListsTheRuntimesScores() async throws {
        let (root, descriptor, backend, manager, selector) = try fixture()
        defer { try? FileManager.default.removeItem(at: root) }
        #expect(try await selector.find(text: "hello") == [FactTemplateFinding(template: "age", variant: "adult", confidence: 0.7)])
        let request = try #require(await backend.request)
        #expect(request.labels.map(\.id) == ["categories/age", "variant__age/adult", "variant__age/child"])
        #expect(request.taskRecipe == "arctic-template-selector-v1")
        #expect(request.multiLabel && request.limit == 3)
        await backend.set(.incomplete)
        await #expect(throws: FactExtractionError.inferenceFailed("incomplete selector output")) { _ = try await selector.find(text: "hello") }
        #expect(await manager.unloadIfIdle(packageID: descriptor.packageID))
        await backend.set(.invalid)
        await #expect(throws: FactExtractionError.inferenceFailed("invalid selector probability")) { _ = try await selector.find(text: "hello") }
        #expect(await manager.unloadIfIdle(packageID: descriptor.packageID))
        await backend.set(.failure)
        await #expect(throws: RuntimeFailure.unavailableBackend) { _ = try await selector.find(text: "hello") }
        #expect(await manager.unloadIfIdle(packageID: descriptor.packageID))
    }
}
