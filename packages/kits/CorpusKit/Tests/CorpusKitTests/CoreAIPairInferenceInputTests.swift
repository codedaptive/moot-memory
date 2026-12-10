import Testing
import Foundation
@testable import CorpusKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

@Suite("CoreAIPairInference batch input planning", .scratchDirectory)
struct CoreAIPairInferenceInputTests {

    @Test("the accounting wrapper reports the scorer's placement and forwards the re-attempt")
    func accountedScorerForwardsPlacement() async {
        struct Placed: PairInference {
            var backend: String { "placed" }
            func logits(query: String, spans: [String]) async throws -> [Float] { [] }
            func computePlacement() async -> ComputePlacement? { .fallback(.gpu, reason: "busy") }
        }
        let wrapped = RuntimeAccountedPairScorer(
            ProviderPairScorer(profile: .minilmL6, inference: Placed()),
            allocation: RuntimeModelAllocationLease(id: "placed", release: { _ in }))
        #expect(await wrapped.computePlacement() == .fallback(.gpu, reason: "busy"))
    }

    @Test("rows pad onto the planned shape: ids with [PAD], segments with 0, mask 0, padded rows all pad")
    func rowsPadOntoTheShape() {
        let long = PairTokens(ids: [101, 7, 102, 9, 102], tokenTypeIDs: [0, 0, 0, 1, 1])
        let short = PairTokens(ids: [101, 102, 3, 102], tokenTypeIDs: [0, 0, 1, 1])
        let shape = InferenceShape(rows: 16, length: 128)
        let batch = CoreAIPairInference.batchInputs(pairs: [long, short], shape: shape, padTokenID: 0)
        #expect(batch.rows == 2 && batch.shape == shape)
        #expect(batch.ids.count == 16 * 128 && batch.types.count == 16 * 128 && batch.mask.count == 16 * 128)
        #expect(Array(batch.ids[0..<6]) == [101, 7, 102, 9, 102, 0])
        #expect(Array(batch.types[0..<6]) == [0, 0, 0, 1, 1, 0])
        #expect(Array(batch.mask[0..<6]) == [1, 1, 1, 1, 1, 0])
        #expect(Array(batch.ids[128..<133]) == [101, 102, 3, 102, 0])
        #expect(Array(batch.types[128..<133]) == [0, 0, 1, 1, 0])
        #expect(Array(batch.mask[128..<133]) == [1, 1, 1, 1, 0])
        #expect(batch.mask[256...].allSatisfy { $0 == 0 } && batch.ids[256...].allSatisfy { $0 == 0 })
        #expect(batch.entrypoint == "r16_l128", "the chunk runs on the entrypoint of its planned shape")
    }

    @Test("a long pair's segment ids and mask end where its tokens end")
    func segmentsFollowTheTokens() {
        let long = PairTokens(ids: [Int32](repeating: 9, count: 200), tokenTypeIDs: [Int32](repeating: 1, count: 200))
        let batch = CoreAIPairInference.batchInputs(pairs: [long], shape: InferenceShape(rows: 1, length: 512), padTokenID: 0)
        #expect(batch.entrypoint == "r1_l512" && batch.ids.count == 512)
        #expect(batch.types[199] == 1 && batch.types[200] == 0 && batch.mask[199] == 1 && batch.mask[200] == 0)
    }

    @Test("an empty pair is one real row of masked pad positions")
    func emptyPair() {
        let batch = CoreAIPairInference.batchInputs(
            pairs: [PairTokens(ids: [], tokenTypeIDs: [])], shape: InferenceShape(rows: 1, length: 32), padTokenID: 5)
        #expect(batch.rows == 1)
        #expect(batch.ids == [Int16](repeating: 5, count: 32))
        #expect(batch.mask == [Float16](repeating: 0, count: 32) && batch.types == [Int16](repeating: 0, count: 32))
        #expect(batch.entrypoint == "r1_l32")
    }
}
