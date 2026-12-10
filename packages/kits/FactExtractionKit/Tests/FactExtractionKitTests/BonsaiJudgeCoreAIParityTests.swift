import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import FactExtractionKitTestSupport
import Foundation
import Testing

#if os(macOS) && canImport(CoreAI)
/// The gated Core AI runs. Serialized: one model is resident at a time.
@Suite(.serialized) struct BonsaiJudgeCoreAIParityTests {
    static func environment(_ key: String) -> URL? {
        guard let path = ProcessInfo.processInfo.environment[key], !path.isEmpty else { return nil }
        return URL(fileURLWithPath: path, isDirectory: true)
    }

    static func load(_ directory: URL) throws -> FactJudgePackage {
        let manifest = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent(FactJudgePackage.manifestName))) as! [String: Any]
        return try FactJudgePackage(directory: directory, templateSHA256: manifest["template_sha256"] as! String)
    }

    /// Every over-limit row is refused, before any model run, with the reason both ports give
    /// (`BonsaiJudgeText.lengthRefusal`), at the package's own max_tokens.
    static func refusesOverLimit(_ judge: any FactJudge, _ package: URL, _ rows: [(FactJudgeCandidate, String, Int)]) async throws {
        #expect(!rows.isEmpty)
        let manifest = try JSONSerialization.jsonObject(with: Data(contentsOf: package.appendingPathComponent(FactJudgePackage.manifestName))) as! [String: Any]
        let limit = manifest["max_tokens"] as! Int
        for (candidate, text, tokens) in rows {
            let reason = BonsaiJudgeText.lengthRefusal(tokens: tokens, maxTokens: limit)!
            await #expect(throws: FactExtractionError.inferenceFailed(reason)) { _ = try await judge.judge(candidate, spanText: text, source: .localOnly) }
            print("bonsai-parity coreai refused over-limit text tokens=\(tokens) max_tokens=\(limit)")
        }
    }

    /// Scores every case; prints each difference and the worst; returns the scores and the over-tolerance rows.
    static func score(_ judge: any FactJudge, _ label: String, _ cases: [(String, FactJudgeCandidate, String, Double)]) async throws
        -> (scores: [Double], over: [String]) {
        var worst = 0.0, scores: [Double] = [], over: [String] = []
        for (row, candidate, text, expected) in cases {
            let observed = try await judge.judge(candidate, spanText: text, source: .localOnly).localConfidence ?? .nan
            let difference = abs(observed - expected)
            print("bonsai-parity coreai \(label) row=\(row) product=\(observed) lab=\(expected) abs_diff=\(difference)")
            worst = max(worst, difference)
            if difference > BonsaiJudgeConformanceTests.tolerance { over.append("\(row): product \(observed), lab \(expected)") }
            scores.append(observed)
        }
        print("bonsai-parity coreai \(label) max_abs_diff=\(worst) over_tolerance=\(over.count)")
        return (scores, over)
    }

    @Test("an exported coreai bonsai-heads-v1 package scores the shared vectors within 0.01 of the lab",
          .enabled(if: environment("MOOT_BONSAI_HEADS_JUDGE") != nil, "set MOOT_BONSAI_HEADS_JUDGE to a coreai bonsai-heads-v1 package"))
    func exportedHeadsPackage() async throws {
        let directory = try #require(Self.environment("MOOT_BONSAI_HEADS_JUDGE"))
        let package = try Self.load(directory)
        #expect(package.architecture == FactJudgePackage.bonsaiHeadsArchitecture)
        #expect(package.runtime == FactJudgePackage.coreAIRuntime)
        let vectors = try BonsaiJudgeConformanceTests.vectors()
        let rows = zip(vectors.judges.heads.cases + vectors.judges.heads.extraCases, vectors.judges.lora.cases + vectors.judges.lora.extraCases)
        let cases = try rows.filter { $0.0.overLimit != true }.map {
            ($0.rowID, try BonsaiJudgeConformanceTests.candidate($1.claim), $0.text, $0.pTrue)
        }
        let result = try await Self.score(package.judge, "bonsai-heads-v1", cases)
        #expect(result.over.isEmpty, "\(result.over)")
        try await Self.refusesOverLimit(package.judge, directory, rows.filter { $0.0.overLimit == true }.map {
            (try BonsaiJudgeConformanceTests.candidate($1.claim), $0.text, $0.stateIDs.count)
        })
    }

    /// The run `exportedHeadsPackage` makes, over the same shared vectors and through the product judge, without
    /// the parity check: for a trained package, whose scores are its own and not those of the lab stand-in the
    /// vectors carry. The reference generator, `shared/coreai/export_bonsai_judges.py receipt --measure-only`,
    /// measures the package's
    /// receipt from this run. Rust twin: `exported_bonsai_heads_package_scores_for_its_receipt`.
    @Test("an exported coreai bonsai-heads-v1 package scores the shared vectors in 0...1, for its receipt",
          .enabled(if: environment("MOOT_BONSAI_HEADS_JUDGE_MEASURE") != nil, "set MOOT_BONSAI_HEADS_JUDGE_MEASURE to a coreai bonsai-heads-v1 package"))
    func exportedHeadsPackageMeasure() async throws {
        let directory = try #require(Self.environment("MOOT_BONSAI_HEADS_JUDGE_MEASURE"))
        let package = try Self.load(directory)
        #expect(package.architecture == FactJudgePackage.bonsaiHeadsArchitecture)
        #expect(package.runtime == FactJudgePackage.coreAIRuntime)
        let vectors = try BonsaiJudgeConformanceTests.vectors()
        let rows = zip(vectors.judges.heads.cases + vectors.judges.heads.extraCases, vectors.judges.lora.cases + vectors.judges.lora.extraCases)
        let cases = try rows.filter { $0.0.overLimit != true }.map {
            ($0.rowID, try BonsaiJudgeConformanceTests.candidate($1.claim), $0.text, $0.pTrue)
        }
        let result = try await Self.score(package.judge, "bonsai-heads-v1", cases)
        #expect(!result.scores.isEmpty && result.scores.allSatisfy { $0.isFinite && (0...1).contains($0) })
        print("bonsai-measure coreai bonsai-heads-v1 scored=\(result.scores.count)")
        try await Self.refusesOverLimit(package.judge, directory, rows.filter { $0.0.overLimit == true }.map {
            (try BonsaiJudgeConformanceTests.candidate($1.claim), $0.text, $0.stateIDs.count)
        })
    }

    @Test("an exported coreai bonsai-lora-v1 package scores the shared vectors within 0.01 of the lab",
          .enabled(if: environment("MOOT_BONSAI_LORA_JUDGE") != nil, "set MOOT_BONSAI_LORA_JUDGE to a coreai bonsai-lora-v1 package"))
    func exportedLoRAPackage() async throws {
        let directory = try #require(Self.environment("MOOT_BONSAI_LORA_JUDGE"))
        let package = try Self.load(directory)
        #expect(package.architecture == FactJudgePackage.bonsaiLoRAArchitecture)
        #expect(package.runtime == FactJudgePackage.coreAIRuntime)
        let lora = try BonsaiJudgeConformanceTests.vectors().judges.lora
        let rows = lora.cases + lora.extraCases
        let cases = try rows.filter { $0.overLimit != true }.map {
            ($0.rowID, try BonsaiJudgeConformanceTests.candidate($0.claim), $0.text, $0.pTrue)
        }
        let result = try await Self.score(package.judge, "bonsai-lora-v1", cases)
        #expect(result.over.isEmpty, "\(result.over)")
        try await Self.refusesOverLimit(package.judge, directory, rows.filter { $0.overLimit == true }.map {
            (try BonsaiJudgeConformanceTests.candidate($0.claim), $0.text, $0.promptIDs.count)
        })
    }

    @Test("a non-zero adapter is applied and scores within 0.01 of the lab",
          .enabled(if: environment("MOOT_BONSAI_LORA_JUDGE") != nil && environment("MOOT_BONSAI_LORA_NONZERO") != nil,
                   "set MOOT_BONSAI_LORA_JUDGE and MOOT_BONSAI_LORA_NONZERO"))
    func nonZeroAdapter() async throws {
        struct Reference: Decodable { let rows: [BonsaiJudgeConformanceTests.LoRACase] }
        let directory = try #require(Self.environment("MOOT_BONSAI_LORA_JUDGE"))
        let nonzero = try #require(Self.environment("MOOT_BONSAI_LORA_NONZERO"))
        let reference = try JSONDecoder().decode(Reference.self, from: Data(contentsOf: nonzero.appendingPathComponent("reference.json")))
        let rows = try reference.rows.map { ($0.rowID, try BonsaiJudgeConformanceTests.candidate($0.claim), $0.text, $0.pTrue) }
        // The zero adapter first, then released, so one model is resident at a time.
        var zero: [Double] = []
        do {
            let package = try Self.load(directory)
            zero = try await Self.score(package.judge, "bonsai-lora-v1 zero-adapter", rows).scores
        }
        let manifest = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent(FactJudgePackage.manifestName))) as! [String: Any]
        let files = manifest["files"] as! [String: String]
        let file = { (role: String) in directory.appendingPathComponent(files[role]!) }
        let judge = try CoreAIBonsaiLoRAJudge(base: file("base"), adapter: nonzero.appendingPathComponent("adapter.safetensors"),
                                              answerRows: file("answer_rows"), tokenizer: file("tokenizer"),
                                              maxTokens: manifest["max_tokens"] as! Int)
        for row in reference.rows {
            #expect(judge.ids(try BonsaiJudgeConformanceTests.candidate(row.claim), spanText: row.text) == row.promptIDs, "\(row.rowID)")
        }
        let applied = try await Self.score(judge, "bonsai-lora-v1 nonzero-adapter", rows)
        #expect(applied.over.isEmpty, "\(applied.over)")
        let moved = zip(zero, applied.scores).map { abs($0 - $1) }.max() ?? 0
        print("bonsai-parity coreai nonzero-adapter max_move_from_zero_adapter=\(moved)")
        #expect(moved > BonsaiJudgeConformanceTests.tolerance)
    }
}
#endif
