#if os(macOS) && canImport(CoreAI)
import Testing
import ModelRuntimeKit
@testable import FactExtractionKitProviders

@Suite struct ArcticGraphLoadTests {
    private struct Graph {
        let outputs: [String]
    }

    private enum LoadError: Error, Equatable {
        case refused(Int)
        case unexpectedEntrypoint(String)
    }

    @Test func finderMemberPropagatesLoadErrorUnchanged() {
        #expect(throws: LoadError.refused(256)) {
            _ = try ArcticGraphForm.finderMember.graphs(
                lengths: [128, 256], headOrder: ["categories"], outputs: { $0.outputs }
            ) { name -> Graph? in
                switch name {
                case "main_l128": return Graph(outputs: ["categories"])
                case "main_l256": throw LoadError.refused(256)
                default: throw LoadError.unexpectedEntrypoint(name)
                }
            }
        }
    }

    @Test func nilStandaloneMainIsUnsupportedPackage() {
        #expect(throws: RuntimeFailure.unsupportedPackage) {
            _ = try ArcticGraphForm.standalone.graphs(
                lengths: [512], headOrder: ["categories"], outputs: { (graph: Graph) in graph.outputs },
                load: { _ in nil }
            )
        }
    }

    @Test func nilFinderMemberGraphIsAssetMismatch() {
        #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try ArcticGraphForm.finderMember.graphs(
                lengths: [128, 256], headOrder: ["categories"], outputs: { $0.outputs }
            ) { name -> Graph? in
                switch name {
                case "main_l128": return Graph(outputs: ["categories"])
                case "main_l256": return nil
                default: throw LoadError.unexpectedEntrypoint(name)
                }
            }
        }
    }

    @Test func missingHeadOutputIsAssetMismatch() {
        #expect(throws: RuntimeFailure.assetMismatch) {
            _ = try ArcticGraphForm.standalone.graphs(
                lengths: [512], headOrder: ["categories", "variant__age"], outputs: { $0.outputs },
                load: { _ in Graph(outputs: ["categories"]) }
            )
        }
    }
}
#endif
