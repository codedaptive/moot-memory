import CryptoKit
import FactExtractionKit
@testable import FactExtractionKitProviders
import FactExtractionKitTestSupport
import Foundation
import Testing

extension BonsaiJudgeConformanceTests {
    @Test("the safetensors reader reads float32 tensors and refuses every malformed layout")
    func safetensorsReader() throws {
        let good = Self.safetensors([("a", [2, 2], [1, 2, 3, 4]), ("b", [1], [-0.5])], header: ["__metadata__": ["format": "pt"]])
        let file = try SafetensorsFile(data: good, what: "t")
        #expect(file.tensors["a"] == SafetensorsFile.Tensor(shape: [2, 2], values: [1, 2, 3, 4]))
        #expect(file.tensors["b"]?.values == [-0.5])
        #expect(file.tensors.count == 2)

        func refused(_ data: Data) -> Bool { (try? SafetensorsFile(data: data, what: "t")) == nil }
        func raw(_ header: [String: Any], data: Int) -> Data {
            let json = try! JSONSerialization.data(withJSONObject: header)
            var out = Data()
            withUnsafeBytes(of: UInt64(json.count).littleEndian) { out.append(contentsOf: $0) }
            return out + json + Data(count: data)
        }
        #expect(refused(Data([1, 2, 3])))                                       // shorter than the length
        #expect(refused(Data([255, 255, 255, 255, 255, 255, 255, 127])))        // length beyond the file
        #expect(refused(raw(["a": ["dtype": "F16", "shape": [2], "data_offsets": [0, 4]]], data: 4)))
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [2], "data_offsets": [0, 4]]], data: 4)))   // span is not the shape
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [-1], "data_offsets": [0, 4]]], data: 4)))
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [true], "data_offsets": [0, 4]]], data: 4))) // a boolean dimension
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [1], "data_offsets": [4, 8]]], data: 8)))   // a gap at the start
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [1], "data_offsets": [0, 4]]], data: 8)))   // unread bytes at the end
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [1], "data_offsets": [0, 4]],
                             "b": ["dtype": "F32", "shape": [1], "data_offsets": [0, 4]]], data: 4)))   // an overlap
        #expect(refused(raw(["a": ["dtype": "F32", "shape": [Int.max, 2], "data_offsets": [0, 4]]], data: 4)))
        #expect(refused(raw(["__metadata__": ["n": 1]], data: 0)))
        #expect(refused(Data(count: 8) + Data("[]".utf8)))                      // not an object
        #expect(refused(Self.safetensors([("a", [2], [1, .nan])])))
        #expect(refused(Self.safetensors([("a", [1], [-.infinity])])))
        // A slice that does not start at index 0 reads as the same file.
        let sliced = (Data([9, 9]) + good).dropFirst(2)
        #expect(try SafetensorsFile(data: sliced, what: "t").tensors == file.tensors)
    }

    #if os(macOS) && canImport(CoreAI)
    @Test("an adapter is exactly rank-8 .a/.b pairs")
    func adapterPairs() throws {
        let pair: [String: SafetensorsFile.Tensor] = [
            "layers.12.mlp.up_proj.a": .init(shape: [8, 4], values: Array(repeating: 0, count: 32)),
            "layers.12.mlp.up_proj.b": .init(shape: [6, 8], values: Array(repeating: 0, count: 48))]
        try CoreAIBonsaiLoRAJudge.checkPairs(pair)
        var lonely = pair; lonely["layers.12.mlp.up_proj.b"] = nil
        #expect(throws: FactExtractionError.self) { try CoreAIBonsaiLoRAJudge.checkPairs(lonely) }
        var rank4 = pair; rank4["layers.12.mlp.up_proj.a"] = .init(shape: [4, 8], values: Array(repeating: 0, count: 32))
        #expect(throws: FactExtractionError.self) { try CoreAIBonsaiLoRAJudge.checkPairs(rank4) }
        var stray = pair; stray["layers.12.mlp.up_proj.c"] = .init(shape: [1], values: [0])
        #expect(throws: FactExtractionError.self) { try CoreAIBonsaiLoRAJudge.checkPairs(stray) }
        #expect(throws: FactExtractionError.self) { try CoreAIBonsaiLoRAJudge.checkPairs([:]) }
    }
    #endif
}
