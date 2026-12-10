// quantizeImpact.swift
//
// Fixed-point quantization of a float weight to an Int32 impact (§2.2).

import Foundation

// MARK: - Fixed-point quantization

/// Round-half-to-even (banker's rounding) as required by retrieval algorithms
/// reference §2.2. Swift's standard rounding rounds half-away-from-zero
/// (`.toNearestOrAwayFromZero`), which differs at the .5 boundary. We pin
/// `.toNearestOrEven` for cross-language bit-identity.
///
/// - Parameter value: the float64 value to quantize.
/// - Returns: `round_half_even(value * QUANT_SCALE)` as Int32.
public func quantizeImpact(_ value: Double) -> Int32 {
    let scaled = value * Double(invertedIndexQuantScale)
    // Foundation's Decimal or manual banker's rounding.
    let rounded = scaled.rounded(.toNearestOrEven)
    let clamped = max(Double(Int32.min), min(Double(Int32.max), rounded))
    return Int32(clamped)
}
