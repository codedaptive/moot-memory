//! `Projector`: the graph's two-layer text and class projector.
use candle_nn::{linear, Linear, VarBuilder};

pub(super) struct Projector {
    pub(super) linear_1: Linear,
    pub(super) linear_2: Linear,
}

impl Projector {
    pub(super) fn load(vb: VarBuilder<'_>, hidden: usize) -> candle_core::Result<Self> {
        Ok(Self {
            linear_1: linear(hidden, hidden, vb.pp("linear_1"))?,
            linear_2: linear(hidden, hidden, vb.pp("linear_2"))?,
        })
    }
}
