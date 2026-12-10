use candle_core::Tensor;
use crate::nuextract_qwen2::NuExtractQwen2;

pub(super) enum QuantizedModel {
    Qwen2(NuExtractQwen2),
}

impl QuantizedModel {
    pub(super) fn forward(&mut self, input: &Tensor, offset: usize) -> candle_core::Result<Tensor> {
        match self {
            Self::Qwen2(model) => model.forward(input, offset),
        }
    }
}
