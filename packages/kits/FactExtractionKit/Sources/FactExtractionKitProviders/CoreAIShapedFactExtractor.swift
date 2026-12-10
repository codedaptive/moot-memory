#if os(macOS)
import CoreAI
import CryptoKit
import FactExtractionKit
import Foundation

/// Native Tiny host for the retained ordinary extraction path.
/// Template selection, when installed, belongs to SelectedTinyFactExtractor.
public actor CoreAIShapedFactExtractor: FactExtractor {
    public nonisolated let spec: FactExtractorModelSpec
    private let package: NativeFactPackage
    private let log: @Sendable (String) -> Void
    private var generator: CoreAINuExtractEngine?

    public init(packageURL: URL, log: @escaping @Sendable (String) -> Void = { _ in }) throws {
        let bytes = try Data(contentsOf: packageURL)
        let package = try JSONDecoder().decode(NativeFactPackage.self, from: bytes)
        try package.validate()
        self.package = package
        self.log = log
        let digest = SHA256.hash(data: Data("native-shaped-recipe-v5\n".utf8) + bytes)
            .map { String(format: "%02x", $0) }.joined()
        spec = .init(providerID: "apple-coreai-shaped-facts-v1",
            modelID: "numind/NuExtract-tiny-v1.5",
            modelVersion: digest, schemaVersion: "shaped-kgfacts-v1",
            extractorKind: .specializedModel, maximumInputCharacters: 1536,
            maximumFactsPerSource: 16)
    }

    public func extract(_ request: FactExtractionRequest) async throws -> FactExtractionResponse {
        guard request.maximumFacts > 0, request.maximumFacts <= spec.maximumFactsPerSource,
              request.sourceText.unicodeScalars.count <= spec.maximumInputCharacters else {
            throw FactExtractionError.invalidRequest("native fact request exceeds recipe bounds")
        }
        let selected = package.shapes
        let qualifiedAt = Date()
        var candidates: [FactCandidate] = []
        if !selected.isEmpty {
            if generator == nil {
                generator = try await Self.engine(package)
            }
            // Ordinary Tiny fallback uses the generic fact envelope.
            let schema = """
            {
                "facts": [{
                    "subject": "",
                    "predicate": "",
                    "object": "",
                    "supporting sentence": "",
                    "negation_or_uncertainty": ""
                }]
            }
            """
            let prompt = "<|input|>\n### Template:\n\(schema)\n### Text:\n\(request.sourceText)\n\n<|output|>"
            let raw = try await generator!.generate(prompt)
            if package.traceOutputs == true { log("native-facts raw \(raw)") }
            candidates = try Self.decode(raw, predicates: ["facts"], maximum: request.maximumFacts,
                                         sourceText: request.sourceText)
        }
        // Completion here means processed under this exact filtering recipe,
        // not a claim that the source contains no facts. Recipe changes reopen
        // the product's extraction debt through the existing registration path.
        let receipt: [String: Any] = ["source_id": request.sourceID,
            "source_digest": request.sourceDigest, "recipe": spec.modelVersion,
            "mode": "all", "selected": selected.map(\.id),
            "extraction_seconds": Date().timeIntervalSince(qualifiedAt), "candidates": candidates.count]
        if let data = try? JSONSerialization.data(withJSONObject: receipt, options: [.sortedKeys]),
           let line = String(data: data, encoding: .utf8) { log("native-facts \(line)") }
        return .init(sourceDigest: request.sourceDigest, providerID: spec.providerID,
            modelID: spec.modelID, modelVersion: spec.modelVersion,
            schemaVersion: spec.schemaVersion, candidates: candidates)
    }

    /// Generate a shaped template through this extractor's already activated
    /// Tiny engine. No second model instance, worker, or admission path is made.
    func generateShapedPrompt(_ prompt: String, budget: FactWorkBudget) async throws -> String {
        guard budget.maximumChunks > 0, budget.maximumInputTokens > 0,
              budget.maximumFacts > 0 else {
            throw FactExtractionError.invalidRequest("shaped work budget is empty")
        }
        if generator == nil {
            generator = try await Self.engine(package)
        }
        return try await generator!.generate(prompt, budget: budget)
    }

    /// The package's Tiny engine at the fixed prefill shape of the export
    /// receipt beside its asset, read once here.
    private static func engine(_ package: NativeFactPackage) async throws -> CoreAINuExtractEngine {
        let asset = URL(fileURLWithPath: package.extractorAsset)
        return try await CoreAINuExtractEngine(assetURL: asset,
            tokenizerURL: URL(fileURLWithPath: package.extractorTokenizer), maximumNewTokens: 1024,
            prefillTokens: try NuExtractExportReceipt(beside: asset).prefillTokens)
    }

    static func decode(_ raw: String, predicates: Set<String>, maximum: Int,
                       sourceText: String = "") throws -> [FactCandidate] {
        guard let root = try JSONSerialization.jsonObject(with: Data(raw.utf8)) as? [String: Any],
              Set(root.keys) == predicates else {
            throw FactExtractionError.malformedResponse("shaped output has unexpected or missing relations")
        }
        var output: [FactCandidate] = []
        var total = 0
        for predicate in predicates.sorted() {
            guard let rows = root[predicate] as? [[String: String]] else {
                throw FactExtractionError.malformedResponse("shaped relation must contain string records")
            }
            for row in rows {
                guard let subject = row["subject"], let object = row["object"],
                      let evidence = row["evidence"] ?? row["supporting sentence"],
                      let qualifier = row["negation_or_uncertainty"] else {
                    throw FactExtractionError.malformedResponse("shaped fact is missing a field")
                }
                if subject.isEmpty && object.isEmpty && evidence.isEmpty && qualifier.isEmpty { continue }
                total += 1
                guard total < maximum else {
                    throw FactExtractionError.needsSubdivision("shaped fact budget is saturated")
                }
                // No evidence repair. Exact evidence and entity grounding remain
                // the product workflow's responsibility. Unsupported polarity is
                // not converted into a positive KGFact.
                guard qualifier.isEmpty else { continue }
                let relation = predicate == "facts" ? (row["predicate"] ?? "") : predicate
                var quote = evidence
                if quote.isEmpty, predicate == "facts", !subject.isEmpty, !relation.isEmpty, !object.isEmpty {
                    // Tiny often omits a redundant evidence field. Only accept a
                    // lossless reconstruction of the ENTIRE source sentence,
                    // including its verb. Merely co-occurring entities, omitted
                    // negation/conditions, and cross-sentence joins do not qualify.
                    let source = sourceText.trimmingCharacters(in: .whitespacesAndNewlines)
                    let sentence = source.hasSuffix(".") ? String(source.dropLast()) : source
                    if "\(subject) \(relation) \(object)" == sentence { quote = source }
                }
                output.append(.init(subject: subject, predicate: relation, object: object,
                    evidenceQuote: quote, confidence: 0.5, assertionKind: .asserted))
            }
        }
        return output
    }
}
#endif
