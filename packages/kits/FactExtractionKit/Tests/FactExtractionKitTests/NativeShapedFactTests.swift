import Foundation
import Testing
@testable import FactExtractionKitProviders
import FactExtractionKit

#if os(macOS)
@Test func omittedEvidenceRequiresLosslessCompleteSourceReconstruction() throws {
    let raw = #"{"facts":[{"subject":"Alice","predicate":"was born","object":"on March 14","supporting sentence":"","negation_or_uncertainty":""}]}"#
    func quote(_ source: String) throws -> String {
        try #require(CoreAIShapedFactExtractor.decode(raw, predicates: ["facts"], maximum: 16,
            sourceText: source).first).evidenceQuote
    }
    #expect(try quote("Alice was born on March 14.") == "Alice was born on March 14.")
    #expect(try quote("Alice was not born on March 14.") == "")
    #expect(try quote("If Alice was born on March 14.") == "")
    #expect(try quote("Alice was born in May. Bob arrived on March 14.") == "")
}

@Test func shapedCodecKeepsEvidenceAndRejectsUnsupportedPolarity() throws {
    let raw = #"{"birthday_on":[{"subject":"Alice","object":"March 14","evidence":"Alice was born on March 14.","negation_or_uncertainty":""},{"subject":"Bob","object":"May 2","evidence":"Bob was not born on May 2.","negation_or_uncertainty":"not"}]}"#
    let facts = try CoreAIShapedFactExtractor.decode(raw, predicates: ["birthday_on"], maximum: 16)
    #expect(facts.count == 1)
    #expect(facts.first?.evidenceQuote == "Alice was born on March 14.")
    #expect(facts.first?.confidence == 0.5)
    #expect(throws: (any Error).self) {
        try CoreAIShapedFactExtractor.decode(raw, predicates: ["works_at"], maximum: 16)
    }
    #expect(throws: (any Error).self) {
        try CoreAIShapedFactExtractor.decode(raw, predicates: ["birthday_on"], maximum: 1)
    }
}

@Test func tinyManifestDoesNotRequireAClassifierAndRejectsRetiredEngines() throws {
    let tiny = #"{"version":1,"extractorAsset":"/tiny.aimodel","extractorTokenizer":"/tokenizer.json","extractorRevision":"63e2e80c804d9c97f3f19a4aa25613e7beca83c9"}"#
    let decoded=try JSONDecoder().decode(NativeFactPackage.self,from:Data(tiny.utf8))
    #expect(decoded.mode=="all")
    for engine in ["nuextract2","nuextract3"] {
        let raw=tiny.replacingOccurrences(of:"{",with:"{\"engine\":\"\(engine)\",",options:[],range:tiny.startIndex..<tiny.index(after:tiny.startIndex))
        #expect(throws:(any Error).self) {try JSONDecoder().decode(NativeFactPackage.self,from:Data(raw.utf8))}
    }
}
#endif
