use candle_core::Tensor;

/// An RMSNorm weight from the GGUF (f32), applied as HF's Qwen3RMSNorm.
pub(super) struct Norm {
    pub(super) weight: Tensor,
    pub(super) eps: f32,
}

impl Norm {
    pub(super) fn forward(&self, x: &Tensor) -> candle_core::Result<Tensor> {
        candle_nn::ops::rms_norm(x, &self.weight, self.eps)
    }
}
