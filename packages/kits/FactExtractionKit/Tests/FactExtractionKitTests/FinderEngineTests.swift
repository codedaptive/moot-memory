#if os(macOS) && canImport(CoreAI)
import CoreAI
import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import Foundation
import ModelRuntimeKit
import ModelRuntimeKitProviders
import Testing

/// The finder members' Neural Engine forms: the Int16 and
/// Float16 inputs, the padded fp16 output read and each form's unit.
@Suite("finder engine forms")
struct FinderEngineFormTests {
    @Test("outputs pad to a multiple of 32")
    func paddedCount() {
        #expect(EngineOutput.paddedCount(1) == 32)
        #expect(EngineOutput.paddedCount(19) == 32)
        #expect(EngineOutput.paddedCount(32) == 32)
        #expect(EngineOutput.paddedCount(33) == 64)
    }

    @Test("the leading values of a padded fp16 output are read; another width or type is refused")
    func leadingRead() throws {
        let values: [Float16] = (0..<32).map { (i: Int) -> Float16 in Float16(i) / 4 }
        let read: [Float] = try EngineOutput.leading(NDArray(scalars: values, shape: [1, 32]), count: 19)
        let expectedRead: [Float] = (0..<19).map { (i: Int) -> Float in Float(i) / 4 }
        #expect(read == expectedRead)
        #expect(throws: RuntimeFailure.inferenceFailed) { () throws -> [Float] in
            try EngineOutput.leading(NDArray(scalars: [Float16](values.prefix(19)), shape: [1, 19]), count: 19)
        }
        #expect(throws: RuntimeFailure.inferenceFailed) { () throws -> [Float] in
            try EngineOutput.leading(NDArray(scalars: values.map { (v: Float16) -> Float in Float(v) }, shape: [1, 32]),
                                     count: 19)
        }
    }

    @Test("ids narrow to Int16 only inside 0...32767")
    func int16IDs() throws {
        #expect(try EngineOutput.int16IDs([0, 101, 30_521, 32_767]) == [0, 101, 30_521, 32_767])
        #expect(throws: RuntimeFailure.inferenceFailed) { try EngineOutput.int16IDs([32_768]) }
        #expect(throws: RuntimeFailure.inferenceFailed) { try EngineOutput.int16IDs([-1]) }
    }

    @Test("the Arctic member graph takes Int16 ids and a Float16 mask; the standalone graph Int32")
    func arcticInputs() throws {
        let member = try ArcticGraphForm.finderMember.inputs(tokens: [101, 2_023, 102], padTokenID: 0, length: 512)
        let ids = try #require(member["input_ids"]), mask = try #require(member["attention_mask"])
        #expect(ids.scalarType == .int16 && ids.shape == [1, 512])
        #expect(mask.scalarType == .float16 && mask.shape == [1, 512])
        #expect(Self.float16Values(mask) == EngineOutput.mask(real: 3, length: 512))
        let standalone = try ArcticGraphForm.standalone.inputs(tokens: [101, 102], padTokenID: 0, length: 512)
        #expect(standalone["input_ids"]?.scalarType == .int32 && standalone["attention_mask"]?.scalarType == .int32)
        #expect(throws: RuntimeFailure.requestLimitExceeded) {
            try ArcticGraphForm.finderMember.inputs(tokens: Array(repeating: 100, count: 513), padTokenID: 0, length: 512)
        }
        #expect(ArcticGraphForm.finderMember.entrypoint(length: 512) == "main_l512" && ArcticGraphForm.standalone.entrypoint(length: 512) == "main")
    }

    /// An fp16 array's values, copied out of its borrowed view.
    static func float16Values(_ array: NDArray) -> [Float16]? {
        guard let values = array.view(as: Float16.self).contiguousElements else { return nil }
        var copied: [Float16] = []
        for index in 0..<values.count { copied.append(values[index]) }
        return copied
    }

    @Test("a missing asset fails at once with unavailableBackend, on no unit")
    func missingAssetFailsAtOnce() async {
        let missing = FileManager.default.temporaryDirectory.appendingPathComponent("absent-\(UUID().uuidString).aimodel")
        let placements = ModelPlacements()
        await #expect(throws: RuntimeFailure.unavailableBackend) {
            _ = try await CoreAIModelLoad.model(contentsOf: missing, preferring: .neuralEngine, name: "missing",
                                                recordingIn: placements)
        }
        // No rung was tried, so nothing was placed.
        #expect(placements.all().isEmpty)
    }

    @Test("finder members prefer the Neural Engine; the float32 graphs prefer the GPU")
    func units() {
        #expect(ArcticGraphForm.finderMember.unit == .neuralEngine)
        #expect(ArcticGraphForm.standalone.unit == .gpu)
        #expect(CoreAIRuntimeClassifierFactory.preferredUnit == .neuralEngine)
    }

    @Test("GLiClass refuses descriptors without a member manifest or with a cross-attention scorer",
          arguments: ["missing manifest", "cross-attn"])
    func gliclassMemberRefusals(_ scenario: String) async throws {
        let root = try FactFinderPackageConformanceTests.package()
        defer { try? FileManager.default.removeItem(at: root) }
        let member = root.appendingPathComponent("fact_gliclass_plain_s42")
        let model = member.appendingPathComponent("selector.aimodel")
        let tokenizer = member.appendingPathComponent("tokenizer.json")
        try Data("not a model".utf8).write(to: model)
        try FileManager.default.copyItem(at: GliclassSelectorConformanceTests.conformance
            .appendingPathComponent("gliclass_tokenizer_v1.json"), to: tokenizer)
        let config = member.appendingPathComponent("config.json")
        try Data(#"{"scorer_type":"cross-attn"}"#.utf8).write(to: config)
        let manifest = member.appendingPathComponent("member_manifest.json")
        let files = scenario == "cross-attn" ? [model, tokenizer, manifest, config] : [model, tokenizer]
        let assets = try files.map { url in
            let data = try Data(contentsOf: url)
            return ModelAsset(name: url.lastPathComponent, path: url.path,
                sha256: SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined(), bytes: Int64(data.count))
        }
        let descriptor = ModelPackageDescriptor(packageID: "p", checkpointRevision: "r", assets: assets,
            tokenizerHash: "", architecture: "gliclass-coreai", precision: "fp16", backendABI: "coreai-gliclass-v1",
            adapterVersion: "1", supportedTaskKinds: ["classification"], languages: ["en"], inputLimit: 65_536,
            outputLimit: 0, installedBytes: 1, estimatedPeakBytes: 1)
        await #expect(throws: RuntimeFailure.unsupportedPackage) {
            try await CoreAIRuntimeClassifierFactory(modelURL: model, tokenizerURL: tokenizer).load(descriptor: descriptor)
        }
    }

    @Test("a GLiClass window pads ids, marks segments from the separator and averages each label's span")
    func gliclassInputs() throws {
        let shape = GliclassRuntimeShape(labelCapacity: 2, sequenceLength: 8, temperature: 1, classTokenPooling: .average)
        let windowIDs: [Int32] = [1, 50_368, 7, 50_368, 8, 50_369, 9]
        let labelSpans: [Range<Int>] = [1..<3, 3..<5]
        let window = GliclassWindow(ids: windowIDs, labelSpans: labelSpans, separator: 5)
        let inputs = try GliclassWindowInputs(window: window, shape: shape)
        let expectedIDs: [Int32] = [1, 50_368, 7, 50_368, 8, 50_369, 9, GliclassPromptEncoder.padTokenID]
        #expect(inputs.ids == expectedIDs)
        #expect(inputs.realTokens == 7)
        let expectedSegments: [Int32] = [0, 0, 0, 0, 0, 1, 1, 1]
        #expect(inputs.segments == expectedSegments)
        let expectedPool: [Float] = [0, 0.5, 0.5, 0, 0, 0, 0, 0, 0, 0, 0, 0.5, 0.5, 0, 0, 0]
        #expect(inputs.pool == expectedPool)
        let expectedMask: [Float16] = [1, 1, 1, 1, 1, 1, 1, 0]
        #expect(EngineOutput.mask(real: 7, length: 8) == expectedMask)
        #expect(throws: RuntimeFailure.inferenceFailed) { () throws -> GliclassWindowInputs in
            try GliclassWindowInputs(window: window, shape: GliclassRuntimeShape(labelCapacity: 1, sequenceLength: 8, temperature: 1, classTokenPooling: .average))
        }
    }
}

/// A real exported `kgf-finders-v2` Core AI package against the lab: skipped
/// unless `MOOT_KGF_FINDERS_PACKAGE` names the package directory (the
/// export's `router/coreai/`, whose parent holds `router_reference.json`).
/// Every seed member loads through the product factories with no unit named,
/// so on its form's unit (the Neural Engine), one at a time;
/// `RuntimeFactFinders` routes each reference span as a one-span record as
/// the product does. Every span's send list must be exactly the lab's. With
/// `MOOT_KGF_FINDERS_HOLD_SECONDS` the first member keeps running the first
/// span that long before it unloads, for a stack sample of this process (its
/// pid is printed).
enum FinderEngineLive {
    static let packageKey = "MOOT_KGF_FINDERS_PACKAGE"
    static var package: URL? {
        guard let path = ProcessInfo.processInfo.environment[packageKey], !path.isEmpty else { return nil }
        return URL(fileURLWithPath: path, isDirectory: true)
    }

    /// The export's `router/router_reference.json`: per reference span and
    /// group, the lab's send list for the span as a one-span record.
    struct Reference: Decodable {
        struct Group: Decodable { let send: [String] }
        struct Span: Decodable {
            let rowID: String, spanIndex: Int, text: String
            let groups: [String: Group]
            enum CodingKeys: String, CodingKey { case rowID = "row_id", spanIndex = "span_index", text, groups }
        }
        let spans: [Span]
    }

    /// A member descriptor over every file the member holds, as the product's
    /// `ProcessModelRuntime.gliclassMemberDescriptor` / `arcticMemberDescriptor`
    /// list them (those builders live in the app target).
    static func descriptor(_ directory: URL, member: FactFinderMember) throws -> ModelPackageDescriptor {
        var assets = try files(in: directory.appendingPathComponent("selector.aimodel"))
        let side = member == .gliclass ? ["tokenizer.json", GliclassMemberManifest.fileName] : ["vocab.txt", ArcticMemberManifest.fileName]
        for name in side { assets.append(try asset(directory.appendingPathComponent(name), name: name)) }
        let installed = assets.reduce(Int64(0)) { $0 + $1.bytes }
        let draft = ModelPackageDescriptor(packageID: "",
            checkpointRevision: assets.first { $0.name == GliclassMemberManifest.fileName }!.sha256, assets: assets,
            tokenizerHash: member == .gliclass ? assets.first { $0.name == "tokenizer.json" }!.sha256 : "",
            architecture: member == .gliclass ? "gliclass-coreai" : "arctic-finder-member-coreai", precision: "fp16",
            backendABI: member == .gliclass ? "coreai-gliclass-v1" : ArcticMemberManifest.architectureName,
            adapterVersion: "kgf-finders-selected-tiny-v2", supportedTaskKinds: ["classification"], languages: ["en"],
            inputLimit: 64 * 1024, outputLimit: 0, installedBytes: installed, estimatedPeakBytes: installed * 3 + 268_435_456)
        return ModelPackageDescriptor(packageID: try draft.derivedPackageID(),
            checkpointRevision: draft.checkpointRevision, assets: draft.assets, tokenizerHash: draft.tokenizerHash,
            architecture: draft.architecture, precision: draft.precision, backendABI: draft.backendABI,
            adapterVersion: draft.adapterVersion, supportedTaskKinds: draft.supportedTaskKinds,
            languages: draft.languages, inputLimit: draft.inputLimit, outputLimit: draft.outputLimit,
            installedBytes: draft.installedBytes, estimatedPeakBytes: draft.estimatedPeakBytes)
    }

    private static func files(in root: URL) throws -> [ModelAsset] {
        guard let enumerator = FileManager.default.enumerator(at: root, includingPropertiesForKeys: [.isRegularFileKey])
        else { throw RuntimeFailure.assetMismatch }
        var assets: [ModelAsset] = []
        for case let url as URL in enumerator {
            guard try url.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else { continue }
            let relative = url.resolvingSymlinksInPath().path.dropFirst(root.resolvingSymlinksInPath().path.count + 1)
            assets.append(try asset(url, name: "model/" + relative))
        }
        return assets.sorted { $0.name < $1.name }
    }

    private static func asset(_ url: URL, name: String) throws -> ModelAsset {
        let data = try Data(contentsOf: url)
        return ModelAsset(name: name, path: url.path,
            sha256: SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined(), bytes: Int64(data.count))
    }
}

@Test("an exported kgf-finders-v2 Core AI package routes every reference span as the lab does",
      .enabled(if: FinderEngineLive.package != nil, "set MOOT_KGF_FINDERS_PACKAGE to an export's router/coreai/"))
func exportedFindersDecideAsTheLab() async throws {
    let directory = try #require(FinderEngineLive.package)
    let package = try FactFinderPackage(directory: directory, runtime: "gliclass-coreai")
    let reference = try JSONDecoder().decode(FinderEngineLive.Reference.self,
        from: Data(contentsOf: directory.deletingLastPathComponent().appendingPathComponent("router_reference.json")))
    // One member loaded at a time, as the fact batch runs them: each pass covers every span, then unloads.
    var passes = Array(repeating: [FactSelectorPass](), count: reference.spans.count)
    var finders: RuntimeFactFinders?
    for (index, member) in package.members.enumerated() {
        let memberDirectory = member.seed.directory
        let descriptor = try FinderEngineLive.descriptor(memberDirectory, member: member.variant.kind)
        try descriptor.validateIdentity()
        try descriptor.validateAssets()
        let backend: any ModelRuntimeBackend = member.variant.kind == .gliclass
            ? try await CoreAIRuntimeClassifierFactory(modelURL: memberDirectory.appendingPathComponent("selector.aimodel"),
                tokenizerURL: memberDirectory.appendingPathComponent("tokenizer.json")).load(descriptor: descriptor)
            : try await CoreAIArcticSelectorFactory(directory: memberDirectory).load(descriptor: descriptor)
        let current = try RuntimeFactFinders(package: package) { _, _, request in try await backend.classify(request) }
        for (spanIndex, span) in reference.spans.enumerated() {
            passes[spanIndex].append(try await current.findPass(index, spans: [span.text]))
        }
        if index == 0, let hold = ProcessInfo.processInfo.environment["MOOT_KGF_FINDERS_HOLD_SECONDS"].flatMap(Double.init),
           let first = reference.spans.first {
            print("finders-engine hold pid=\(ProcessInfo.processInfo.processIdentifier) seconds=\(hold)")
            let clock = ContinuousClock(), end = clock.now.advanced(by: .seconds(hold))
            var runs = 0
            while clock.now < end { _ = try await current.findPass(index, spans: [first.text]); runs += 1 }
            print("finders-engine hold done runs=\(runs)")
        }
        await backend.unload()
        finders = current
    }
    let router = try #require(finders)
    var differing: [String] = []
    for (spanIndex, span) in reference.spans.enumerated() {
        let want = ["fact", "factoid"].flatMap { span.groups[$0]?.send ?? [] }
        let got = try router.route(spans: [span.text], passes: passes[spanIndex]).map(\.finding.template)
        if want != got { differing.append("\(span.rowID)#\(span.spanIndex): lab \(want), product \(got)") }
    }
    print("finders-engine spans=\(reference.spans.count) differing=\(differing.count) pid=\(ProcessInfo.processInfo.processIdentifier)")
    #expect(differing.isEmpty, "\(differing)")
}
#endif
