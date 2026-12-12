use super::cross_attn_scorer::CrossAttnScorer;
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use std::collections::HashMap;

const WEIGHTS: [(&str, &[f32], &[usize]); 20] = [
    ("q.weight", &[0.5, -0.2, 0.1, 0.0, 0.3, 0.4, -0.1, 0.2, -0.2, 0.1, 0.6, -0.3, 0.0, 0.2, -0.4, 0.5], &[4, 4]),
    ("q.bias", &[0.1, -0.1, 0.05, 0.0], &[4]),
    ("k.weight", &[0.2, 0.1, -0.3, 0.4, -0.5, 0.3, 0.2, 0.1, 0.1, -0.4, 0.3, 0.2, 0.3, 0.2, 0.1, -0.2], &[4, 4]),
    ("k.bias", &[0.0, 0.1, -0.05, 0.02], &[4]),
    ("v.weight", &[0.4, -0.1, 0.2, 0.3, 0.1, 0.5, -0.2, 0.0, -0.3, 0.2, 0.4, 0.1, 0.2, 0.0, 0.1, 0.6], &[4, 4]),
    ("v.bias", &[0.05, 0.0, -0.1, 0.1], &[4]),
    ("out.weight", &[0.6, 0.1, -0.2, 0.0, 0.0, 0.5, 0.3, -0.1, 0.2, -0.3, 0.4, 0.1, -0.1, 0.2, 0.0, 0.7], &[4, 4]),
    ("out.bias", &[0.0, 0.02, -0.03, 0.01], &[4]),
    ("q_norm.weight", &[1.0, 0.9, 1.1, 1.2], &[4]),
    ("q_norm.bias", &[0.0, 0.1, -0.1, 0.05], &[4]),
    ("kv_norm.weight", &[0.8, 1.0, 1.2, 0.9], &[4]),
    ("kv_norm.bias", &[0.05, 0.0, 0.1, -0.05], &[4]),
    ("norm.weight", &[1.1, 0.9, 1.0, 0.8], &[4]),
    ("norm.bias", &[0.0, -0.05, 0.05, 0.1], &[4]),
    (
        "score_mlp.0.weight",
        &[
            0.1, -0.2, 0.3, 0.0, 0.2, 0.1, -0.1, 0.4, -0.3, 0.2, 0.1, 0.5, -0.2, 0.0, 0.3, 0.1, 0.2, 0.4, -0.1, 0.1, 0.3,
            -0.3, 0.2, 0.0, 0.0, -0.1, 0.2, -0.4, 0.1, 0.5, 0.0, 0.2,
        ],
        &[4, 8],
    ),
    ("score_mlp.0.bias", &[0.1, 0.0, -0.1, 0.05], &[4]),
    ("score_mlp.2.weight", &[0.5, -0.3, 0.2, 0.4, -0.2, 0.6, 0.1, -0.5], &[2, 4]),
    ("score_mlp.2.bias", &[0.0, 0.1], &[2]),
    ("score_mlp.4.weight", &[0.7, -0.4], &[1, 2]),
    ("score_mlp.4.bias", &[0.2], &[1]),
];
const LABELS: [f32; 8] = [0.6, -0.2, 0.4, 0.1, -0.3, 0.9, 0.2, -0.7];
const TEXT: [f32; 12] = [0.9, -0.5, 0.3, 1.2, 0.2, 0.8, -0.6, 0.1, -0.4, 0.3, 1.0, 0.5];
const MASKED_KEY_ALTERED: [f32; 12] = [5.0, -3.0, 2.0, -1.0, 0.2, 0.8, -0.6, 0.1, -0.4, 0.3, 1.0, 0.5];

#[test]
fn cross_attn_scorer_forward() -> candle_core::Result<()> {
    let device = Device::Cpu;
    let mut tensors = HashMap::new();
    for (name, values, shape) in WEIGHTS {
        tensors.insert(name.to_string(), Tensor::from_slice(values, shape, &device)?);
    }
    let scorer = CrossAttnScorer::load(VarBuilder::from_tensors(tensors, DType::F32, &device), 4, 2, 4)?;
    let labels = Tensor::from_slice(&LABELS, (1, 2, 4), &device)?;
    let rows: [(&str, &[f32; 12], [u32; 3], [f32; 2]); 3] = [
        ("first key masked", &TEXT, [0, 1, 1], [-0.066216, -0.131245]),
        ("masked key altered", &MASKED_KEY_ALTERED, [0, 1, 1], [-0.066216, -0.131245]),
        ("all keys kept", &TEXT, [1, 1, 1], [0.127717, 0.068567]),
    ];
    for (name, text, mask, expected) in rows {
        let text = Tensor::from_slice(text, (1, 3, 4), &device)?;
        let mask = Tensor::from_slice(&mask, (1, 3), &device)?;
        let logits = scorer.forward(&text, &labels, &mask)?.to_vec1::<f32>()?;
        assert_eq!(logits.len(), 2, "{name}");
        for (got, want) in logits.iter().zip(expected) {
            assert!((got - want).abs() < 1e-5, "{name}: {logits:?} != {expected:?}");
        }
    }
    Ok(())
}
