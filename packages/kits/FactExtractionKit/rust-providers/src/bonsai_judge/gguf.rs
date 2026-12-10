use super::errors::{failed, invalid};
use super::norm::Norm;
use super::projection::{Projection, Weight};
use super::BONSAI_LORA_RANK;
use candle_core::quantized::{gguf_file, GgmlDType, QTensor};
use candle_core::{DType, Device, Tensor};
use fact_extraction_kit::FactExtractionError;
use std::collections::BTreeMap;
use std::fs::File;

/// Reads named tensors from an open GGUF.
pub(super) struct Gguf<'a> {
    pub(super) content: &'a gguf_file::Content,
    pub(super) file: &'a mut File,
    pub(super) device: &'a Device,
    pub(super) eps: f32,
}

impl Gguf<'_> {
    pub(super) fn tensor(&mut self, name: &str, on: &Device) -> Result<QTensor, FactExtractionError> {
        self.content.tensor(self.file, name, on).map_err(|_| invalid(format!("the base GGUF has no tensor {name}")))
    }

    /// An RMSNorm weight, as f32 on the base's device.
    pub(super) fn norm(&mut self, name: &str) -> Result<Norm, FactExtractionError> {
        let device = self.device.clone();
        let weight = self.tensor(name, &device)?.dequantize(&device).map_err(failed)?.to_dtype(DType::F32).map_err(failed)?;
        Ok(Norm { weight, eps: self.eps })
    }

    /// A projection that must be the exact Q4_0 the lab writes, at its Qwen3
    /// shape [rows, cols]; with `slot`, its LoRA pair is taken from `adapter`
    /// and checked to be A [8, cols] and B [rows, 8].
    pub(super) fn projection(
        &mut self,
        name: &str,
        rows: usize,
        cols: usize,
        slot: Option<String>,
        adapter: &mut BTreeMap<String, (Tensor, Tensor)>,
    ) -> Result<Projection, FactExtractionError> {
        let device = self.device.clone();
        let weight = self.tensor(name, &device)?;
        if weight.dtype() != GgmlDType::Q4_0 || weight.shape().dims() != [rows, cols] {
            return Err(invalid(format!("{name} is not a Q4_0 [{rows}, {cols}] matrix")));
        }
        let lora = match slot {
            None => None,
            Some(slot) => {
                let (a, b) = adapter.remove(&slot).ok_or_else(|| invalid(format!("the adapter has no {slot}")))?;
                if a.dims() != [BONSAI_LORA_RANK, cols] || b.dims() != [rows, BONSAI_LORA_RANK] {
                    return Err(invalid(format!("the adapter's {slot} has the wrong shape")));
                }
                Some((a.to_device(&device).map_err(failed)?, b.to_device(&device).map_err(failed)?))
            }
        };
        Ok(Projection { weight: Weight::new(weight, &device).map_err(failed)?, lora })
    }
}
