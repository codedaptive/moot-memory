/// The rotary inverse frequencies and the cos/sin scale, as HF transformers'
/// `_compute_default_rope_parameters` / `_compute_yarn_parameters` compute them
/// for Qwen3. Bonsai's config sets `rope_scaling` YaRN (factor 4, original
/// 8,192 positions), which the GGUF records as `qwen3.rope.scaling.*`; HF
/// applies it at every length, so short texts are rotated by it too. beta_fast
/// 32 and beta_slow 1 are HF's defaults (the GGUF carries no beta keys), and
/// the correction range is truncated (floor / ceil), HF's default.
pub(super) fn rope_frequencies(
    head_dim: usize,
    theta: f64,
    yarn: Option<(f64, f64)>,
) -> (Vec<f32>, f32) {
    let half = head_dim / 2;
    // torch: base ** (arange(0, dim, 2).float() / dim), in float32.
    let pos_freqs: Vec<f32> = (0..half).map(|i| (theta as f32).powf((2 * i) as f32 / head_dim as f32)).collect();
    let Some((factor, original)) = yarn else {
        return (pos_freqs.iter().map(|p| 1.0 / p).collect(), 1.0);
    };
    let correction_dim = |rotations: f64| {
        (head_dim as f64 * (original / (rotations * 2.0 * std::f64::consts::PI)).ln()) / (2.0 * theta.ln())
    };
    let low = correction_dim(32.0).floor().max(0.0);
    let high = correction_dim(1.0).ceil().min(head_dim as f64 - 1.0);
    let high = if low == high { high + 0.001 } else { high };
    let inv: Vec<f32> = pos_freqs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let ramp = ((i as f32 - low as f32) / (high as f32 - low as f32)).clamp(0.0, 1.0);
            let extrapolation = 1.0 - ramp;
            let interpolated = 1.0 / (factor as f32 * p);
            interpolated * (1.0 - extrapolation) + (1.0 / p) * extrapolation
        })
        .collect();
    let attention_factor = if factor <= 1.0 { 1.0 } else { 0.1 * factor.ln() + 1.0 };
    (inv, attention_factor as f32)
}
