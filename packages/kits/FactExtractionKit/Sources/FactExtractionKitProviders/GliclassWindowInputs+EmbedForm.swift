import FactExtractionKit
import ModelRuntimeKit

extension GliclassWindowInputs {
    /// The inputs a member's `embed_l<L>` function takes, read from the
    /// asset's inputs: there is no manifest key for it, so the asset itself
    /// says which form it was exported in.
    enum EmbedForm: Equatable, Sendable {
        /// Int32 `input_ids` and `segment_ids`. The Neural Engine refuses
        /// Int32 inputs, so this embed runs off the engine.
        case int32IDs
        /// Float16 `input_hi`, `input_lo` (`TokenIDSplit.hiLo`) and
        /// `segment_ids`, which the Neural Engine accepts, so the embed may run on it.
        case float16HiLo

        /// The exact input names of this form's embed function.
        var inputNames: Set<String> {
            switch self {
            case .int32IDs: ["input_ids", "segment_ids"]
            case .float16HiLo: ["input_hi", "input_lo", "segment_ids"]
            }
        }

        /// The scalar type every input of this form takes.
        var scalar: GraphInput.Scalar { self == .float16HiLo ? .float16 : .int32 }

        /// The form whose input set `inputs` (name → input) is exactly, every
        /// input [1, `length`] of that form's type.
        ///
        /// - Throws: `RuntimeFailure.assetMismatch` for any other set, shape or
        ///   type: inputs that are neither Float16 `input_hi`, `input_lo`,
        ///   `segment_ids` nor Int32 `input_ids`, `segment_ids`, each [1, L].
        ///   The factory's own asset validation is typed `assetMismatch`, and
        ///   the manager passes it through unchanged.
        init(inputs: [String: GraphInput], length: Int) throws {
            let names = Set(inputs.keys)
            guard let form = [Self.int32IDs, .float16HiLo].first(where: { $0.inputNames == names }),
                  inputs.values.allSatisfy({ $0 == GraphInput(shape: [1, length], scalar: form.scalar) }) else {
                throw RuntimeFailure.assetMismatch
            }
            self = form
        }
    }
}
