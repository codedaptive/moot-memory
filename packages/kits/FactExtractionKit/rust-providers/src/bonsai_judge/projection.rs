use super::BONSAI_LORA_SCALE;
use candle_core::quantized::{QMatMul, QTensor};
use candle_core::{DType, Device, Module, Tensor};

/// One projection: the GGUF's weight (`Weight`), with an optional run-time LoRA
/// pair (A [rank, in], B [out, rank]) added as `scale · (x Aᵀ) Bᵀ`.
pub(super) struct Projection {
    pub(super) weight: Weight,
    pub(super) lora: Option<(Tensor, Tensor)>,
}

/// A projection weight in the form its device runs exactly.
///
/// On Metal the Q4_0 kernels multiply float activations by the dequantized
/// blocks, so the GGUF weight runs as is (measured 1e-5 from the lab). candle's
/// CPU Q4_0 kernel quantizes the activations to Q8_0 first, which moved P(true)
/// by up to 0.021 (over the 0.01 bar), so on the CPU the weight is held as the
/// dense fp16 t · s16 (exact: s16 is an fp16 scale and t is -1, 0 or 1) and
/// widened to f32 for each product, the lab's own fp32 arithmetic. That costs
/// 2 bytes a weight resident instead of 0.56.
pub(super) enum Weight {
    Quantized(QMatMul),
    DenseF16(Tensor),
}

impl Weight {
    pub(super) fn new(qtensor: QTensor, device: &Device) -> candle_core::Result<Self> {
        Ok(if device.is_cpu() {
            Self::DenseF16(qtensor.dequantize_f16(device)?)
        } else {
            Self::Quantized(QMatMul::from_qtensor(qtensor)?)
        })
    }

    fn forward(&self, x: &Tensor) -> candle_core::Result<Tensor> {
        match self {
            Self::Quantized(weight) => weight.forward(x),
            Self::DenseF16(weight) => x.broadcast_matmul(&weight.to_dtype(DType::F32)?.t()?),
        }
    }
}

impl Projection {
    pub(super) fn forward(&self, x: &Tensor) -> candle_core::Result<Tensor> {
        let y = self.weight.forward(x)?;
        match &self.lora {
            None => Ok(y),
            Some((a, b)) => y + (x.broadcast_matmul(&a.t()?)?.broadcast_matmul(&b.t()?)? * BONSAI_LORA_SCALE as f64)?,
        }
    }
}
