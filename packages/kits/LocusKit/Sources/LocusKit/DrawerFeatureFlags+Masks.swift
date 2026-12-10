import Foundation
import SubstrateTypes
import SubstrateKernel
// ─────────────────────────────────────────────────────────────────
// DO NOT REIMPLEMENT SUBSTRATE MATH.
// Substrate primitives are conformance-gated across both ports; a local copy drifts.
// ─────────────────────────────────────────────────────────────────
import SubstrateLib

public extension DrawerFeatureFlags {

    /// The operational bits the capture seam keeps from a frame's
    /// `featureFlags`, and that every drawer copy (branch, promote, merge)
    /// carries: the 12-bit feature region (0xFFF000) plus the vault-class
    /// bit 30. Bits 26–29 are derived signals their own duties write, so a
    /// frame never sets them.
    static let captureMask: Int64 = 0xFFF000 | isVaultClass.rawValue

    /// The bits every content write clears in the same UPDATE that changes
    /// `content`: bit 19 (retained, always cleared), bit 27 (the span rows
    /// describe the previous content), and bits 28 and 29 (the extraction
    /// outcome described the previous content, so the drawer owes a fresh
    /// extraction attempt). Applied as `operationalBitmap & ~clearedOnContentWrite`.
    static let clearedOnContentWrite: Int64 =
        hasCurrentRepresentation.rawValue | spanIndexed.rawValue
        | factsExtracted.rawValue | factsRejected.rawValue

}
