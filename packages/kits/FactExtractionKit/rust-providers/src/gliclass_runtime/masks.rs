//! The attention masks the encoder layers add: padding and the local window.
use candle_core::{DType, Device, Tensor};

pub(super) fn attention_mask(mask: &Tensor, seq_len: usize) -> candle_core::Result<Tensor> {
    let values = mask.flatten_all()?.to_vec1::<u32>()?;
    let values = values
        .into_iter()
        .map(|value| if value == 0 { f32::NEG_INFINITY } else { 0.0 })
        .collect::<Vec<_>>();
    Tensor::from_vec(values, (1, 1, 1, seq_len), mask.device())?.to_dtype(DType::F32)
}

pub(super) fn local_mask(seq_len: usize, radius: usize, device: &Device) -> candle_core::Result<Tensor> {
    let mut values = Vec::with_capacity(seq_len * seq_len);
    for query in 0..seq_len {
        for key in 0..seq_len {
            values.push(if query.abs_diff(key) <= radius {
                0.0
            } else {
                f32::NEG_INFINITY
            });
        }
    }
    Tensor::from_vec(values, (1, 1, seq_len, seq_len), device)
}
