//! The selector's loaded encoder and heads.
use super::ArcticHead;
use candle_core::Device;
use candle_nn::Linear;
use candle_transformers::models::bert::BertModel;
use std::collections::BTreeMap;

pub(super) struct Head {
    pub(super) spec: ArcticHead,
    pub(super) hidden: Linear,
    pub(super) output: Linear,
}
pub(super) struct Loaded {
    pub(super) model: BertModel,
    pub(super) heads: BTreeMap<String, Head>,
    pub(super) device: Device,
}
