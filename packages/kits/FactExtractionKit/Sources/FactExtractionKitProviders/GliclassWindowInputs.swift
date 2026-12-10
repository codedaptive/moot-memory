import ModelRuntimeKit

/// One window's padded inputs at a shape: `[1, sequenceLength]` ids and
/// segments, the count of real tokens (the scorer builds its mask from it),
/// and a `[1, labelCapacity, sequenceLength]` pooling matrix whose
/// unused rows stay zero, so a request with fewer labels adds none to the prompt.
struct GliclassWindowInputs: Equatable {
    let ids: [Int32]
    let realTokens: Int
    let segments: [Int32]
    /// First-token or average pooling over each label's span, as the shape declares.
    let pool: [Float]

    /// - Throws: `RuntimeFailure.inferenceFailed` when the window does not fit the shape.
    init(window: GliclassWindow, shape: GliclassRuntimeShape) throws {
        let length = shape.sequenceLength, capacity = shape.labelCapacity, count = window.ids.count
        guard count <= length, window.labelSpans.count <= capacity else { throw RuntimeFailure.inferenceFailed }
        ids = window.ids + Array(repeating: GliclassPromptEncoder.padTokenID, count: length - count)
        realTokens = count
        segments = (0..<length).map { Int32($0 >= window.separator ? 1 : 0) }
        var pool = [Float](repeating: 0, count: capacity * length)
        for (row, span) in window.labelSpans.enumerated() {
            switch shape.classTokenPooling {
            case .first:
                pool[row * length + span.lowerBound] = 1
            case .average:
                for position in span { pool[row * length + position] = 1 / Float(span.count) }
            }
        }
        self.pool = pool
    }
}
