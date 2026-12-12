import FactExtractionKit
import ModelRuntimeKit

#if os(macOS) && canImport(CoreAI)
import CoreAI

/// How an Arctic graph takes its token ids and mask. A finder member's form
/// is read per length from its `main_l<L>` inputs (`member(_:length:tokenizer:)`):
/// there is no manifest key for it, so the asset itself says which form it
/// was exported in.
enum ArcticIDForm: Equatable, Sendable {
    /// The standalone selector: Int32 `input_ids` and Int32 `attention_mask`.
    case int32IDs
    /// A `vocab.txt` finder member: Int16 `input_ids` (its 30,522-token
    /// WordPiece vocabulary fits) and Float16 `attention_mask`.
    case int16IDs
    /// A finder member: Float16 `input_hi`, `input_lo` (id = hi * 256 + lo,
    /// `TokenIDSplit.hiLo`) and Float16 `attention_mask`.
    case float16HiLo

    /// The member form whose input set `inputs` (name → input) is exactly,
    /// every input [1, `length`] of that form's type, for a member whose
    /// tokenizer file is `tokenizer`.
    ///
    /// - Throws: `RuntimeFailure.assetMismatch` for any other set, shape or
    ///   type: inputs that are neither Int16 `input_ids` with Float16
    ///   `attention_mask` nor Float16 `input_hi`, `input_lo` and
    ///   `attention_mask`, each [1, L]; and for the Int16 set in a
    ///   `tokenizer.json` member. The factory's own asset validation is
    ///   typed `assetMismatch`, and the manager passes it through unchanged.
    static func member(_ inputs: [String: GraphInput], length: Int,
                       tokenizer: ArcticMemberTokenizer.File) throws -> ArcticIDForm {
        let mask = GraphInput(shape: [1, length], scalar: .float16)
        switch Set(inputs.keys) {
        case ["input_ids", "attention_mask"]
            where inputs["input_ids"] == GraphInput(shape: [1, length], scalar: .int16) && inputs["attention_mask"] == mask:
            // The pinned XLM-R tokenizer.json ids reach 250,001, past Int16's 32,767;
            // only the hi/lo planes (up to 524,287) carry them.
            guard tokenizer == .vocabTxt else { throw RuntimeFailure.assetMismatch }
            return .int16IDs
        case ["input_hi", "input_lo", "attention_mask"] where inputs.values.allSatisfy { $0 == mask }:
            return .float16HiLo
        default:
            throw RuntimeFailure.assetMismatch
        }
    }

    /// The graph's inputs for one span's tokens, padded to `length` positions
    /// with `padTokenID`. Standalone callers use 512.
    ///
    /// - Throws: `RuntimeFailure.requestLimitExceeded` over `length` tokens;
    ///   `RuntimeFailure.inferenceFailed` for an id outside Int16 (`int16IDs`)
    ///   or outside 0...524_287, the hi/lo range (`float16HiLo`).
    func inputs(tokens: [Int32], padTokenID: Int32, length: Int) throws -> [String: NDArray] {
        guard tokens.count <= length else { throw RuntimeFailure.requestLimitExceeded }
        let ids = tokens + Array(repeating: padTokenID, count: length - tokens.count)
        let shape = [1, length]
        switch self {
        case .int32IDs:
            let mask = Array(repeating: Int32(1), count: tokens.count) + Array(repeating: Int32(0), count: length - tokens.count)
            return ["input_ids": NDArray(scalars: ids, shape: shape), "attention_mask": NDArray(scalars: mask, shape: shape)]
        case .int16IDs:
            return ["input_ids": NDArray(scalars: try EngineOutput.int16IDs(ids), shape: shape),
                    "attention_mask": NDArray(scalars: EngineOutput.mask(real: tokens.count, length: length), shape: shape)]
        case .float16HiLo:
            let planes = try TokenIDSplit.hiLo.float16Planes(ids.map { Int($0) })
            return ["input_hi": NDArray(scalars: planes[0], shape: shape), "input_lo": NDArray(scalars: planes[1], shape: shape),
                    "attention_mask": NDArray(scalars: EngineOutput.mask(real: tokens.count, length: length), shape: shape)]
        }
    }
}
#endif
