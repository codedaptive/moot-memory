// CoreAISpanInferenceTests.swift
//
// The Core AI encoder seams' pure parts, no asset needed: the shape ladder
// is read from an asset's entrypoint names and plans a batch onto the
// smallest shape that holds each chunk; a chunk is padded onto its shape as
// Int16 ids and a Float16 mask and runs on the entrypoint named for it; every
// result comes back at its input's index; the fp16 output is read as `Float`; the load policy
// loads on the requested unit, retries a transient engine refusal and reports a fallback in the
// order neural-engine, gpu, cpu; and the
// encoders report the seam's placement through every wrapper. Of these, this file keeps the row
// padding, the entrypoint manifests and the no-asset refusal; the shape ladder is in
// ShapeLadderTests.swift, the fp16 output read in Float16OutputTests.swift, the load policy in
// EngineLoadPolicyTests.swift and its +Reattempt file, and the placement reports in
// EncoderPlacementReportingTests.swift. The asset
// itself is not bundled with the kit; the model path is exercised by the
// Arctic factory proof and the asset-gated cross encoder suites.

import Foundation
import Testing
import CoreAI
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

@Suite("CoreAISpanInference input planning", .scratchDirectory)
struct CoreAISpanInferenceTests {
    @Test("rows pad onto the planned shape as Int16 ids and a Float16 mask, on the entrypoint of that shape")
    func rowsPadOntoTheShape() throws {
        let shape = InferenceShape(rows: 16, length: 128)
        let batch = CoreAISpanInference.batchInputs(
            tokenLists: [[101, 7592, 102], [101, 102], [101, 2088, 2003, 3835, 102]], shape: shape, padTokenID: 0)
        #expect(batch.rows == 3)
        #expect(batch.shape == shape && batch.entrypoint == "r16_l128")
        #expect(batch.ids.count == 16 * 128 && batch.mask.count == 16 * 128)
        #expect(Array(batch.ids[0..<5]) == [101, 7592, 102, 0, 0])
        #expect(Array(batch.mask[0..<5]) == [1, 1, 1, 0, 0])
        #expect(Array(batch.ids[128..<130]) == [101, 102] && Array(batch.mask[128..<131]) == [1, 1, 0])
        #expect(Array(batch.ids[256..<261]) == [101, 2088, 2003, 3835, 102])
        #expect(Array(batch.mask[256..<262]) == [1, 1, 1, 1, 1, 0])
        #expect(batch.mask[(3 * 128)...].allSatisfy { $0 == 0 }, "the padded rows are all mask 0")
        #expect(batch.ids[(3 * 128)...].allSatisfy { $0 == 0 }, "the padded rows are all pad")
    }

    @Test("an empty token list is one real row of masked pad positions on the smallest shape")
    func emptyListGetsPadPositions() throws {
        let plan = try Self.product.plan(tokenCounts: [0])
        #expect(plan == [ShapeLadder.Chunk(indices: [0], shape: InferenceShape(rows: 1, length: 32))])
        let batch = CoreAISpanInference.batchInputs(tokenLists: [[]], shape: plan[0].shape, padTokenID: 7)
        #expect(batch.rows == 1 && batch.entrypoint == "r1_l32")
        #expect(batch.ids == [Int16](repeating: 7, count: 32))
        #expect(batch.mask == [Float16](repeating: 0, count: 32))
    }

    @Test("a top-of-vocabulary id survives the Int16 input")
    func largestVocabularyIDFits() throws {
        let batch = CoreAISpanInference.batchInputs(
            tokenLists: [[101, 30521, 102]], shape: InferenceShape(rows: 1, length: 32), padTokenID: 0)
        #expect(Array(batch.ids[0..<3]) == [101, 30521, 102])
    }

    @Test("both apple manifests record an fp16 export whose shapes read as a ladder")
    func manifestsListTheEntrypoints() throws {
        // #filePath = …/packages/kits/CorpusKit/Tests/CorpusKitTests/<file>;
        // six components up is the repo root.
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { root = root.deletingLastPathComponent() }
        for name in ["encoder-models-apple.json", "cross-encoder-models-apple.json"] {
            let url = root.appendingPathComponent("tools/encoder-models/\(name)")
            let json = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
            let ext = try #require(json["ext"] as? [String: Any])
            let export = try #require(ext["coreai_export"] as? [String: Any], "\(name): no ext.coreai_export")
            #expect(export["dtype"] as? String == "float16", "\(name)")
            let shapes = try #require(export["shapes"] as? [String], "\(name): no shapes")
            let ladder = try ShapeLadder(entrypointNames: shapes)
            #expect(ladder.shapes.count == shapes.count, "\(name): every recorded shape is r<rows>_l<length>, once")
            #expect(ladder.maxLength == json["max_sequence"] as? Int, "\(name): the longest shape is the profile's max_sequence")
        }
    }

    @Test("a directory without an .aimodel is modelUnavailable, named by the seam")
    func noAssetIsModelUnavailable() throws {
        let dir = TestScratch.directory
            .appendingPathComponent("coreai-seam-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        #expect(throws: EncoderError.self) { try CoreAISpanInference.locateAsset(in: dir) }
        try FileManager.default.createDirectory(
            at: dir.appendingPathComponent("ArcticEmbedS.aimodel"), withIntermediateDirectories: true)
        #expect(try CoreAISpanInference.locateAsset(in: dir).lastPathComponent == "ArcticEmbedS.aimodel")
    }
}
