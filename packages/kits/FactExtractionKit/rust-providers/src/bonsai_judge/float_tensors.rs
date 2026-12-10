use super::errors::{failed, invalid};
use candle_core::{DType, Device, Tensor};
use fact_extraction_kit::FactExtractionError;
use std::collections::HashMap;
use std::path::Path;

/// Reads a safetensors file whose every tensor is float32 and finite, onto the CPU.
pub(super) fn float_tensors(path: &Path, what: &str) -> Result<HashMap<String, Tensor>, FactExtractionError> {
    let tensors = candle_core::safetensors::load(path, &Device::Cpu).map_err(|_| invalid(format!("the {what} is not a valid safetensors file")))?;
    for tensor in tensors.values() {
        if tensor.dtype() != DType::F32 {
            return Err(invalid(format!("the {what} holds a tensor that is not float32")));
        }
        // A judge's weights are finite; a NaN or infinity would only surface later as a score the stage refuses.
        let values = tensor.flatten_all().and_then(|t| t.to_vec1::<f32>()).map_err(failed)?;
        if !values.iter().all(|v| v.is_finite()) {
            return Err(invalid(format!("the {what} holds a value that is not finite")));
        }
    }
    Ok(tensors)
}
