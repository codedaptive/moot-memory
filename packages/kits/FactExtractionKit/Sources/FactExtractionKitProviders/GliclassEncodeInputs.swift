import ModelRuntimeKit

enum GliclassEncodeInputs {
    static func check(_ inputs: [String: GraphInput], length: Int, hidden: Int, labelCapacity: Int,
                      textFeatures: Bool) throws {
        var expected = [
            "embeddings": GraphInput(shape: [1, length, hidden], scalar: .float16),
            "attention_mask": GraphInput(shape: [1, length], scalar: .float16),
            "label_pool": GraphInput(shape: [1, labelCapacity, length], scalar: .float16),
        ]
        if textFeatures { expected["text_mask"] = GraphInput(shape: [1, length], scalar: .float16) }
        guard inputs == expected else { throw RuntimeFailure.assetMismatch }
    }
}
