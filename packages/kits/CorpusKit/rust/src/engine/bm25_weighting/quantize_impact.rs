// quantize_impact.rs: `quantize_impact`, fixed-point quantization of a float impact.

use crate::engine::inverted_index::QUANT_SCALE;

// MARK: — Fixed-point quantization

/// Round-half-to-even (banker's rounding), pinned per §2.2.
///
/// `round_half_even(value * QUANT_SCALE)` as i32.
pub fn quantize_impact(value: f64) -> i32 {
    let scaled = value * QUANT_SCALE as f64;
    let rounded = round_half_even(scaled);
    rounded.clamp(i32::MIN as f64, i32::MAX as f64) as i32
}

/// Banker's rounding: round to nearest; on exact half, round to even.
fn round_half_even(x: f64) -> f64 {
    let floor = x.floor();
    let frac = x - floor;
    if (frac - 0.5).abs() < f64::EPSILON * 4.0 {
        // Exactly at 0.5 (within floating-point tolerance): round to even.
        let floor_i = floor as i64;
        if floor_i % 2 == 0 { floor } else { floor + 1.0 }
    } else {
        x.round()
    }
}
