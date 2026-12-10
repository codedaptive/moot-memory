// ImpactPosting.swift
//
// Sparse-lane posting entry. Additive-only: a new field has a default value in
// every initialiser, so existing call sites do not break. Fields are added in
// this file, never locally in a consuming lane.
//
// ImpactPosting.impact is i32 for bit-identical scoring across ports
// (integer-only path, §2.2).

import Foundation

// MARK: - ImpactPosting

/// One entry in an inverted index posting list (item-id-ordered; impact is used for scoring and block-max accounting, not for list ordering).
///
/// The `impact` field is an INTEGER (i32) — the result of quantising
/// a float weight via round-half-to-even at QUANT_SCALE=100
/// (retrieval algorithms reference §2.2). All scoring arithmetic on
/// the sparse lane uses integers, making it bit-identical across Swift
/// and Rust.
///
/// Postings within a term's list are sorted by item_id ascending
/// (the WAND pivoting invariant: §2.1, sorted by doc_id ASC). The
/// index builder is responsible for maintaining this order.
///
/// Thread-safety: value type, Sendable.
public struct ImpactPosting: Sendable, Equatable {

    /// The owning item identifier.
    public let itemID: String

    /// Quantised per-term impact for this item. INTEGER.
    /// impact = quantize(float_weight, scale=100, round=half-even).
    /// Scoring: score(item) = Σ_term query_weight[term] * impact.
    /// Never a raw float at query time — quantisation happens once at
    /// index build.
    public let impact: Int32

    /// Designated initialiser.
    ///
    /// New fields must have defaults so existing callers are unaffected.
    public init(itemID: String, impact: Int32) {
        self.itemID = itemID
        self.impact = impact
    }
}
