//! `CANDLE_NL_PROJECTION_SEED`.

/// Projection seed for the binary Engram lane.
///
/// Encodes "CANDLNL1" in ASCII big-endian:
/// C(0x43) A(0x41) N(0x4E) D(0x44) L(0x4C) N(0x4E) L(0x4C) 1(0x31).
///
/// Distinct from the seam-based MiniLM seed (`MINILM_PROJECTION_SEED
/// = 0x4D49_4E4C_4D5F_7631`). Binary engrams produced by this provider
/// and the seam-based one are NOT comparable under Hamming distance — the
/// different seeds guarantee different projections even if the same float
/// vector were fed in. The schema's `model_id` field distinguishes them.
pub const CANDLE_NL_PROJECTION_SEED: u64 = 0x4341_4E44_4C4E_4C31;
