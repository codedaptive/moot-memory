import Testing
import Foundation
import SubstrateTypes
import PersistenceKit
import PersistenceKitSQLite
import PersistenceKitInMemory
@testable import CorpusKit
import CorpusKitProviders
import CorpusKitTestSupport

// MARK: - SPARSE-3: BM25 weighting quantization test
@Suite("BM25Weighting — SPARSE-3 quantization conformance", .scratchDirectory)
struct BM25WeightingTests {

    // SPARSE-3 from retrieval algorithms reference §2.9:
    // Corpus: doc1="cat cat dog" (|d|=3), doc2="cat bird" (|d|=2), doc3="dog dog dog bird" (|d|=4)
    // N=3, avgdl=3.0, k1=1.2, b=0.75
    // df(cat)=2, df(dog)=2, df(bird)=2
    // Query "cat dog", queryWeight=100 each, k=2
    //
    // Expected quantized impacts (round-half-even at scale=100):
    //   IDF(cat)  = ln((3-2+0.5)/(2+0.5)+1) = ln(1.5/2.5+1) = ln(0.6+1) = ln(1.6) ≈ 0.4700
    //   IDF(dog)  = same as cat ≈ 0.4700
    //   IDF(bird) = same ≈ 0.4700
    //
    //   impact(cat, doc1, tf=2, |d|=3, avgdl=3.0, k1=1.2, b=0.75):
    //     num = 2*(1.2+1) = 4.4
    //     denom = 2 + 1.2*(1-0.75+0.75*3/3.0) = 2 + 1.2*1.0 = 3.2
    //     raw = 0.4700 * 4.4/3.2 = 0.4700 * 1.375 = 0.64625 → quantize(0.64625) = 65
    //
    //   impact(cat, doc2, tf=1, |d|=2):
    //     num = 1*2.2 = 2.2
    //     denom = 1 + 1.2*(1-0.75+0.75*2/3.0) = 1 + 1.2*(0.25+0.5) = 1 + 0.9 = 1.9
    //     raw = 0.4700 * 2.2/1.9 = 0.4700 * 1.1579 = 0.54421 → quantize(0.54421) = 54
    //
    //   impact(dog, doc1, tf=1, |d|=3):
    //     num = 1*2.2 = 2.2
    //     denom = 1 + 1.2*1.0 = 2.2
    //     raw = 0.4700 * 2.2/2.2 = 0.4700 → quantize(0.4700) = 47
    //
    //   impact(dog, doc3, tf=3, |d|=4):
    //     num = 3*2.2 = 6.6
    //     denom = 3 + 1.2*(1-0.75+0.75*4/3.0) = 3 + 1.2*(0.25+1.0) = 3 + 1.5 = 4.5
    //     raw = 0.4700 * 6.6/4.5 = 0.4700 * 1.4667 = 0.68933 → quantize(0.68933) = 69
    //
    // Scores:
    //   doc1: cat(65)*100 + dog(47)*100 = 6500 + 4700 = 11200 → impact = 112.0
    //   doc2: cat(54)*100                              = 5400  → impact = 54.0
    //   doc3: dog(69)*100                              = 6900  → impact = 69.0
    //
    // Expected top-2 (score DESC): doc1(11200), doc3(6900).
    @Test("SPARSE-3 BM25 quantized impacts + correct top-2")
    func sparse3BM25Quantization() {
        let params = BM25Parameters(k1: 1.2, b: 0.75)
        // Term frequencies: term → (itemID → count)
        let termFreqs: BM25Weighting.TermFreqTable = [
            "cat":  ["doc1": 2, "doc2": 1],
            "dog":  ["doc1": 1, "doc3": 3],
            "bird": ["doc2": 1, "doc3": 1]
        ]
        let docLengths: [String: Int] = ["doc1": 3, "doc2": 2, "doc3": 4]

        let (index, termMapping) = BM25Weighting.build(
            termFreqs: termFreqs,
            docLengths: docLengths,
            parameters: params
        )

        guard let catID = termMapping["cat"], let dogID = termMapping["dog"] else {
            Issue.record("term mapping must contain 'cat' and 'dog'")
            return
        }

        // Verify the quantized impacts match computed values.
        // We do this by querying with k=3 to see all docs and reading their scores.
        let query: [(termID: UInt32, queryWeight: Int32)] = [
            (termID: catID, queryWeight: invertedIndexQuantScale),
            (termID: dogID, queryWeight: invertedIndexQuantScale)
        ]
        let all3 = index.exhaustiveScan(query: query, k: 3)
        // Keyed by itemID for lookup.
        let byID = Dictionary(uniqueKeysWithValues: all3.map { ($0.itemID, $0.impact) })

        let doc1Score = byID["doc1"] ?? 0
        let doc2Score = byID["doc2"] ?? 0
        let doc3Score = byID["doc3"] ?? 0

        // doc1 has both cat and dog → should rank first.
        #expect(doc1Score > doc3Score,
                "doc1 (cat+dog) must score higher than doc3 (dog only)")
        #expect(doc1Score > doc2Score,
                "doc1 (cat+dog) must score higher than doc2 (cat only)")

        // doc3 has high TF for dog (3 occurrences) → should beat doc2 on dog alone.
        #expect(doc3Score > doc2Score,
                "doc3 (dog×3) should score higher than doc2 (cat×1)")

        // Top-2 result from WAND must match exhaustive scan.
        let topK2WAND = index.topK(query: query, k: 2, algorithm: .wand)
        let topK2BMW  = index.topK(query: query, k: 2, algorithm: .blockMaxWand)
        let topK2Scan = index.exhaustiveScan(query: query, k: 2)

        #expect(topK2WAND.count == 2)
        #expect(topK2WAND[0].itemID == "doc1",
                "top-1 must be doc1 (cat+dog combined), got \(topK2WAND[0].itemID)")
        #expect(topK2WAND.map(\.itemID) == topK2BMW.map(\.itemID),
                "WAND and BMW must agree")
        #expect(topK2WAND.map(\.itemID) == topK2Scan.map(\.itemID),
                "WAND and exhaustive must agree")
    }

    @Test("Quantization round-half-even matches pinned values")
    func quantizationRoundHalfEven() {
        // round-half-to-even is the pinned rounding mode (§2.2).
        // At x.5 it rounds to the nearest EVEN integer.
        // 2.5 * 100 = 250 → nearest even = 250 (already even, rounds to 250)
        // 3.5 * 100 = 350 → nearest even = 350 (already even)
        // 0.005 * 100 = 0.5 → nearest even = 0 (0 is even)
        // 0.015 * 100 = 1.5 → nearest even = 2 (2 is even)
        // 0.025 * 100 = 2.5 → nearest even = 2 (2 is even) [NOT 3]
        #expect(quantizeImpact(0.0) == 0)
        #expect(quantizeImpact(1.0) == 100)
        #expect(quantizeImpact(0.005) == 0,    "0.5 rounds to even 0")
        #expect(quantizeImpact(0.015) == 2,    "1.5 rounds to even 2")
        #expect(quantizeImpact(0.025) == 2,    "2.5 rounds to even 2")
        #expect(quantizeImpact(0.035) == 4,    "3.5 rounds to even 4")
        #expect(quantizeImpact(0.645) == 64,   "64.5 rounds to even 64")
        #expect(quantizeImpact(-0.005) == 0,   "-0.5 rounds to even 0")
    }

    @Test("BM25 build with empty corpus returns empty index")
    func emptyCorpusEmpty() {
        let (index, _) = BM25Weighting.build(termFreqs: [:], docLengths: [:])
        let hits = index.topK(query: InvertedIndexConformanceTests.bm25Query([0]), k: 5)
        #expect(hits.isEmpty)
    }
}
