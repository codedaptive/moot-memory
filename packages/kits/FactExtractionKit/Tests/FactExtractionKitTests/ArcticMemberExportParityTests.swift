#if os(macOS) && canImport(CoreAI)
import CorpusKitProviders
import FactExtractionKit
@testable import FactExtractionKitProviders
import Foundation
import ModelRuntimeKit
import Testing

/// Smoke test of a real exported Arctic finder member (`arctic-finder-member-coreai`)
/// against the lab's reference scores (plan 3 A1 round trip). Skipped unless
/// `MOOT_ARCTIC_FINDER_MEMBER` names the member directory: an Arctic member
/// subdirectory of an exported `kgf-finders-v2` package (the export's
/// `coreai/`). `reference.json` (`labels`, `temperature`, `length` 512, and
/// `spans` with `input_ids` and `probabilities`) is read from the member
/// directory. The Rust twin is `rust-providers/tests/arctic_member_export_parity.rs`
/// on `candle/`; the GLiClass twin of this test is
/// `GliclassSelectorExportParityTests.swift`.
///
/// The member loads through the product path: `CoreAIArcticSelectorFactory`
/// (the member's fp16 `main_l512` on the Neural Engine) behind the finders'
/// Arctic request (`categories/<label>` ids in head order, the span as is).
/// The product's WordPiece ids for every span must equal the lab's
/// `input_ids`, and every label's probability must be within the tolerance
/// below of the reference. The output lists every label over 0.01, the
/// per-label report bound, which the fp16 engine form does not hold everywhere.
enum ArcticExportParity {
    static let environmentKey = "MOOT_ARCTIC_FINDER_MEMBER"
    /// The bound this test reports against: 0.01 per label probability. The
    /// fp16 engine form exceeds it on some labels; `tolerance` is what passes.
    static let reportBound = 0.01
    /// The largest accepted |product - reference| per label probability. The
    /// member runs the fp16 Neural Engine graph, and fp16 moves an Arctic
    /// probability by up to 0.0124 against the fp32 lab model (fact_arctic on
    /// the engine re-export, lab e9f118c's own round trip; this test measures
    /// the same figure through the product path). The contract bars a finder
    /// member on its gate decisions, not per label (CONTRACT C14 2.0.5,
    /// `exportedFindersDecideAsTheLab`), so this bound is a drift alarm set
    /// above that measured spread, not the contract's bar.
    static let tolerance = 0.02

    /// The member directory the variable names. Only an unset variable skips
    /// the test; a set variable naming a directory without a valid member
    /// fails it when the member files are read.
    static var member: URL? {
        guard let path = ProcessInfo.processInfo.environment[environmentKey], !path.isEmpty else { return nil }
        return URL(fileURLWithPath: path, isDirectory: true)
    }

    struct Reference: Decodable {
        struct Span: Decodable {
            let rowID: String
            let spanIndex: Int
            let text: String
            let inputIDs: [Int32]
            let probabilities: [Double]
            enum CodingKeys: String, CodingKey {
                case rowID = "row_id", spanIndex = "span_index", text, inputIDs = "input_ids", probabilities
            }
        }
        let labels: [String]
        let temperature: Double
        let length: Int
        let spans: [Span]
    }
}

@Test("an exported arctic-finder-member-coreai member reproduces the lab reference",
      .enabled(if: ArcticExportParity.member != nil, "set MOOT_ARCTIC_FINDER_MEMBER to an Arctic member of the export's coreai/"))
func exportedArcticFinderMemberForwardParity() async throws {
    let directory = try #require(ArcticExportParity.member)
    let reference = try JSONDecoder().decode(ArcticExportParity.Reference.self,
        from: Data(contentsOf: directory.appendingPathComponent("reference.json")))
    let manifest = try ArcticMemberManifest(directory: directory)
    #expect(reference.labels == manifest.labels)
    #expect(reference.temperature == manifest.temperature)
    #expect(reference.length == 512)
    #expect(manifest.sequenceLengths == [512])

    // The descriptor the product builds for an Arctic member (`FinderEngineLive.descriptor`
    // mirrors `ProcessModelRuntime.arcticMemberDescriptor`), checked as the manager checks it.
    let descriptor = try FinderEngineLive.descriptor(directory, member: .arctic)
    try descriptor.validateIdentity()
    try descriptor.validateAssets()
    let backend = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
    // The ids `CoreAIArcticSelectorBackend.classify` feeds the graph.
    let vocab = directory.appendingPathComponent("vocab.txt")
    let tokenizer = try WordPieceTokenizer(contentsOf: vocab,
        vocabID: descriptor.assets.first { $0.name == "vocab.txt" }!.sha256, maxTokens: Int.max)

    var worst = (difference: 0.0, span: "", label: "")
    var idMismatches: [String] = [], overTolerance: [String] = [], overReport: [String] = []
    for span in reference.spans {
        let name = "\(span.rowID)#\(span.spanIndex)"
        let ids = tokenizer.tokenize(span.text)
        if ids != span.inputIDs {
            let first = Array(zip(ids, span.inputIDs)).firstIndex { $0 != $1 } ?? min(ids.count, span.inputIDs.count)
            idMismatches.append("\(name): product \(ids.count) ids, lab \(span.inputIDs.count), first difference at \(first)")
        }
        let request = ClassificationRequest(requestID: UUID(), text: span.text, labels: manifest.routingLabels, multiLabel: true,
            taskRecipe: FactFinderPackage.architectureName, limit: manifest.labels.count, deadline: Date().addingTimeInterval(60))
        let scores = Dictionary(uniqueKeysWithValues: try await backend.classify(request).scores.map { ($0.labelID, $0.value) })
        for (label, expected) in zip(manifest.labels, span.probabilities) {
            let observed = try #require(scores["categories/" + label])
            let difference = abs(observed - expected)
            if difference > worst.difference { worst = (difference, name, label) }
            if difference > ArcticExportParity.reportBound { overReport.append("\(name)/\(label): product \(observed), lab \(expected)") }
            if difference > ArcticExportParity.tolerance { overTolerance.append("\(name)/\(label): product \(observed), lab \(expected)") }
        }
    }
    await backend.unload()
    print("arctic-parity coreai spans=\(reference.spans.count) labels=\(manifest.labels.count) max_abs_diff=\(worst.difference) worst_span=\(worst.span) worst_label=\(worst.label) id_mismatches=\(idMismatches.count) over_0.01=\(overReport.count) over_tolerance=\(overTolerance.count)")
    for line in overReport { print("arctic-parity coreai over_0.01 \(line)") }
    #expect(idMismatches.isEmpty, "\(idMismatches)")
    #expect(overTolerance.isEmpty, "\(overTolerance)")
}

// slow: loads a live Core AI member and scores both reference spans.
@Test("an exported Arctic member matches the lab at both 512 graph boundaries",
      .enabled(if: ArcticExportParity.member != nil, "set MOOT_ARCTIC_FINDER_MEMBER to an Arctic member of the export's coreai/"))
func exportedArcticFinderMemberBoundarySpans() async throws {
    let directory = try #require(ArcticExportParity.member)
    let reference = try JSONDecoder().decode(ArcticExportParity.Reference.self,
        from: Data(contentsOf: directory.appendingPathComponent("reference.json")))
    let manifest = try ArcticMemberManifest(directory: directory)
    #expect(reference.length == 512)
    #expect(manifest.sequenceLengths == [512])
    #expect(reference.labels == manifest.labels)
    #expect(reference.temperature == manifest.temperature)
    let descriptor = try FinderEngineLive.descriptor(directory, member: .arctic)
    try descriptor.validateIdentity()
    try descriptor.validateAssets()
    let tokenizer = try WordPieceTokenizer(contentsOf: directory.appendingPathComponent("vocab.txt"),
        vocabID: descriptor.assets.first { $0.name == "vocab.txt" }!.sha256, maxTokens: Int.max)
    // Retokenization counts real tokens even if a reference stores padded input_ids.
    let tokenized = reference.spans.map { (span: $0, count: tokenizer.tokenize($0.text).count) }
    let shortest = try #require(tokenized.min { $0.count < $1.count }, "reference has no spans")
    let longest = try #require(tokenized.max { $0.count < $1.count }, "reference has no spans")
    #expect(longest.count == 512, "longest span must have 510 content tokens")
    let backend = try await CoreAIArcticSelectorFactory(directory: directory).load(descriptor: descriptor)
    for (name, boundary) in [("shortest", shortest), ("longest", longest)] {
        let span = boundary.span, count = boundary.count
        #expect(ArcticGraphForm.graphLength(tokens: count, lengths: manifest.sequenceLengths) == 512, "\(name) boundary")
        #expect(span.probabilities.count == manifest.labels.count, "\(name) boundary probability count")
        let request = ClassificationRequest(requestID: UUID(), text: span.text, labels: manifest.routingLabels, multiLabel: true,
            taskRecipe: FactFinderPackage.architectureName, limit: manifest.labels.count, deadline: Date().addingTimeInterval(60))
        let scores = Dictionary(uniqueKeysWithValues: try await backend.classify(request).scores.map { ($0.labelID, $0.value) })
        for (label, expected) in zip(manifest.labels, span.probabilities) {
            let observed = try #require(scores["categories/" + label])
            #expect(abs(observed - expected) <= ArcticExportParity.tolerance, "\(name) boundary / \(label)")
        }
        print("arctic-boundary coreai \(name) content_tokens=\(count - 2) scored_labels=\(scores.count)")
    }
    await backend.unload()
}
#endif
