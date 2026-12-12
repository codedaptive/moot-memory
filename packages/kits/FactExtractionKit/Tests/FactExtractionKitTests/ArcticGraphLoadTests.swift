#if os(macOS) && canImport(CoreAI)
import Testing
import FactExtractionKit
import ModelRuntimeKit
@testable import FactExtractionKitProviders

@Suite struct ArcticGraphLoadTests {
    private struct Graph {
        let outputs: [String]
        var inputs: [String: GraphInput] = [:]
    }

    private enum LoadError: Error, Equatable {
        case refused(Int)
        case unexpectedEntrypoint(String)
    }

    private static func int16Set(_ length: Int) -> [String: GraphInput] {
        ["input_ids": GraphInput(shape: [1, length], scalar: .int16),
         "attention_mask": GraphInput(shape: [1, length], scalar: .float16)]
    }

    private static func hiLoSet(_ length: Int) -> [String: GraphInput] {
        ["input_hi": GraphInput(shape: [1, length], scalar: .float16),
         "input_lo": GraphInput(shape: [1, length], scalar: .float16),
         "attention_mask": GraphInput(shape: [1, length], scalar: .float16)]
    }

    @Test func finderMemberPropagatesLoadErrorUnchanged() {
        #expect(throws: LoadError.refused(256)) {
            _ = try ArcticGraphForm.finderMember.graphs(
                lengths: [128, 256], headOrder: ["categories"], tokenizer: .vocabTxt, outputs: { $0.outputs }, inputs: { $0.inputs }
            ) { name -> Graph? in
                switch name {
                case "main_l128": return Graph(outputs: ["categories"], inputs: Self.int16Set(128))
                case "main_l256": throw LoadError.refused(256)
                default: throw LoadError.unexpectedEntrypoint(name)
                }
            }
        }
    }

    @Test func nilStandaloneMainIsUnsupportedPackage() {
        #expect(throws: RuntimeFailure.unsupportedPackage) {
            _ = try ArcticGraphForm.standalone.graphs(
                lengths: [512], headOrder: ["categories"], tokenizer: .vocabTxt, outputs: { (graph: Graph) in graph.outputs },
                inputs: { $0.inputs }, load: { _ in nil }
            )
        }
    }

    @Test func nilFinderMemberGraphIsAssetMismatch() {
        #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try ArcticGraphForm.finderMember.graphs(
                lengths: [128, 256], headOrder: ["categories"], tokenizer: .vocabTxt, outputs: { $0.outputs }, inputs: { $0.inputs }
            ) { name -> Graph? in
                switch name {
                case "main_l128": return Graph(outputs: ["categories"], inputs: Self.int16Set(128))
                case "main_l256": return nil
                default: throw LoadError.unexpectedEntrypoint(name)
                }
            }
        }
    }

    @Test func missingHeadOutputIsAssetMismatch() {
        #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try ArcticGraphForm.standalone.graphs(
                lengths: [512], headOrder: ["categories", "variant__age"], tokenizer: .vocabTxt, outputs: { $0.outputs },
                inputs: { $0.inputs }, load: { _ in Graph(outputs: ["categories"]) }
            )
        }
    }

    /// Each length's id form comes from that length's own inputs; nil
    /// expected: a member graph whose inputs are neither form fails the load
    /// as `RuntimeFailure.assetMismatch`.
    @Test(arguments: [
        ([128: int16Set(128), 256: hiLoSet(256)], [128: ArcticIDForm.int16IDs, 256: .float16HiLo]),
        ([128: int16Set(128), 256: ["input_ids": GraphInput(shape: [1, 256], scalar: .int32)]], nil)
    ] as [([Int: [String: GraphInput]], [Int: ArcticIDForm]?)])
    func finderMemberIDFormPerLength(sets: [Int: [String: GraphInput]], expected: [Int: ArcticIDForm]?) throws {
        let load = { (name: String) -> Graph? in
            Graph(outputs: ["categories"], inputs: sets.first { "main_l\($0.key)" == name }?.value ?? [:])
        }
        guard let expected else {
            #expect(throws: RuntimeFailure.assetMismatch) {
                try ArcticGraphForm.finderMember.graphs(lengths: [128, 256], headOrder: ["categories"], tokenizer: .vocabTxt,
                                                        outputs: { $0.outputs }, inputs: { $0.inputs }, load: load)
            }
            return
        }
        let graphs = try ArcticGraphForm.finderMember.graphs(lengths: [128, 256], headOrder: ["categories"], tokenizer: .vocabTxt,
                                                             outputs: { $0.outputs }, inputs: { $0.inputs }, load: load)
        #expect(graphs.mapValues(\.ids) == expected)
    }

    @Test func standaloneIsInt32IDsWithoutReadingInputs() throws {
        let graphs = try ArcticGraphForm.standalone.graphs(
            lengths: [512], headOrder: ["categories"], tokenizer: .vocabTxt, outputs: { $0.outputs },
            inputs: { _ in Issue.record("standalone inputs were read"); return [:] },
            load: { _ in Graph(outputs: ["categories"]) })
        #expect(graphs.mapValues(\.ids) == [512: .int32IDs])
    }
}
#endif
