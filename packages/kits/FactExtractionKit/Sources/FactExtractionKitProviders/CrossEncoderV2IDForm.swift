import FactExtractionKit
import ModelRuntimeKit

/// How a `cross-encoder-judge-v2` asset's `embed_l<R>` takes its token ids,
/// read from its inputs: there is no manifest key for it. The Core AI scorer
/// (`CoreAICrossEncoderV2Scorer`) maps the asset's input descriptors into
/// `GraphInput` values (`GraphInput.inputs(of:)`); the choice and the planes
/// are kept free of Core AI here so they are unit-tested without an asset.
enum CrossEncoderV2IDForm: Equatable, Sendable {
    /// `input_ids` int32 [1, R]: the int4 packages.
    case inputIDs
    /// `input_hi` and `input_lo` float16 [1, R], id = hi * 256 + lo: the fp16
    /// packages, whose Neural Engine graph refuses int32 inputs.
    case hiLo

    /// The form whose input set `inputs` (name → input) is exactly, every
    /// input shaped [1, `length`]; nil for any other set, shape or type
    /// (an Int16 input is no judge form).
    static func detect(_ inputs: [String: GraphInput], length: Int) -> CrossEncoderV2IDForm? {
        let row = [1, length]
        switch Set(inputs.keys) {
        case ["input_ids"]:
            return inputs["input_ids"] == GraphInput(shape: row, scalar: .int32) ? .inputIDs : nil
        case ["input_hi", "input_lo"]:
            return inputs.values.allSatisfy { $0 == GraphInput(shape: row, scalar: .float16) } ? .hiLo : nil
        default:
            return nil
        }
    }

    /// The hi and lo planes of `ids` (`TokenIDSplit.hiLo`), each digit an
    /// exact Float16.
    ///
    /// - Throws: `FactExtractionError.inferenceFailed` when an id is outside
    ///   0...524_287, the range `TokenIDSplit.hiLo` accepts.
    static func planes(_ ids: [Int32]) throws -> (hi: [Float16], lo: [Float16]) {
        let planes: [[Float16]]
        do {
            planes = try TokenIDSplit.hiLo.float16Planes(ids.map { Int($0) })
        } catch {
            throw FactExtractionError.inferenceFailed("cross-encoder judge token id is outside 0...524_287, the hi/lo form's range")
        }
        return (planes[0], planes[1])
    }
}
