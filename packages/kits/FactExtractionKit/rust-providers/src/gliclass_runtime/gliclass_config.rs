//! A GLiClass finder member's `config.json`, and the configs the Candle graph runs.

use std::path::Path;

use model_runtime_kit::RuntimeFailure;
use serde::Deserialize;

use super::{ClassTokenPooling, GliclassRuntimeShape, LABEL_TOKEN_ID, PAD_TOKEN_ID, TEXT_TOKEN_ID};

#[derive(Debug, Deserialize)]
pub(super) struct GliclassConfig {
    pub(super) architecture_type: String,
    pub(super) class_token_index: u32,
    pub(super) text_token_index: u32,
    #[serde(default = "default_pad")]
    pub(super) pad_token_id: u32,
    pub(super) hidden_size: usize,
    pub(super) max_num_classes: usize,
    #[serde(default)]
    pub(super) use_segment_embeddings: bool,
    pub(super) class_token_pooling: Option<String>,
    #[serde(default = "default_scorer")]
    pub(super) scorer_type: String,
    #[serde(default)]
    pub(super) extract_text_features: bool,
    #[serde(default)]
    pub(super) normalize_features: bool,
    #[serde(default)]
    pub(super) layer_wise: bool,
    #[serde(default)]
    pub(super) squeeze_layers: bool,
    pub(super) encoder_config: EncoderConfig,
}

#[derive(Debug, Deserialize)]
pub(super) struct EncoderConfig {
    pub(super) vocab_size: usize,
    pub(super) hidden_size: usize,
    pub(super) num_hidden_layers: usize,
    pub(super) num_attention_heads: usize,
    pub(super) intermediate_size: usize,
    pub(super) max_position_embeddings: usize,
    pub(super) layer_norm_eps: f64,
    pub(super) global_attn_every_n_layers: usize,
    pub(super) global_rope_theta: f64,
    pub(super) local_attention: usize,
    pub(super) local_rope_theta: f64,
}

fn default_pad() -> u32 { PAD_TOKEN_ID }
fn default_scorer() -> String { "simple".into() }

impl GliclassConfig {
    /// The `config.json` at `path`, admitted for a member of `shape`. A config
    /// that sets `extract_text_features` true is `UnsupportedPackage` whatever
    /// its encoder family, checked before the ModernBERT fields are decoded;
    /// a file that does not read, parse or decode is `AssetMismatch`; then
    /// `validate`.
    pub(super) fn admit(path: &Path, shape: &GliclassRuntimeShape) -> Result<Self, RuntimeFailure> {
        let bytes = std::fs::read(path).map_err(|_| RuntimeFailure::AssetMismatch)?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| RuntimeFailure::AssetMismatch)?;
        if value["extract_text_features"] == serde_json::Value::Bool(true) {
            return Err(RuntimeFailure::UnsupportedPackage);
        }
        let config: Self = serde_json::from_value(value).map_err(|_| RuntimeFailure::AssetMismatch)?;
        config.validate(shape)?;
        Ok(config)
    }

    /// The ModernBERT config must fit the member's shape: `max_num_classes`
    /// equals the member manifest's `max_labels` and the encoder has at least
    /// the shape's sequence length of positions. A stated pooling mode must
    /// equal the shape's mode; an absent mode leaves the shape authoritative.
    /// The scorer head is `mlp` or `simple` (absent is `simple`): those are the
    /// heads this graph runs. Shape mismatches, any other scorer, and true
    /// `normalize_features`, `layer_wise`, `squeeze_layers` or
    /// `extract_text_features` are refused as
    /// `RuntimeFailure::UnsupportedPackage`.
    pub(super) fn validate(&self, shape: &GliclassRuntimeShape) -> Result<(), RuntimeFailure> {
        let encoder = &self.encoder_config;
        if self.architecture_type != "uni-encoder"
            || ![(LABEL_TOKEN_ID,TEXT_TOKEN_ID,PAD_TOKEN_ID),(256000,256001,0)].contains(&(self.class_token_index,self.text_token_index,self.pad_token_id))
            || ![384,768,1024].contains(&self.hidden_size)
            || self.max_num_classes != shape.label_capacity
            || ![50_370,50_371,256003].contains(&encoder.vocab_size)
            || encoder.hidden_size != self.hidden_size
            || ![(384,10,6,576),(768,22,12,1152),(1024,28,16,2624),(384,22,6,1152)].contains(&(encoder.hidden_size,encoder.num_hidden_layers,encoder.num_attention_heads,encoder.intermediate_size))
            || self.class_token_pooling.as_deref().is_some_and(|pooling| pooling != match shape.class_token_pooling {
                ClassTokenPooling::First => "first",
                ClassTokenPooling::Average => "average",
            })
            || !["mlp","simple"].contains(&self.scorer_type.as_str())
            || self.normalize_features || self.layer_wise || self.squeeze_layers || self.extract_text_features
            || encoder.max_position_embeddings < shape.sequence_length
            || encoder.global_attn_every_n_layers != 3
            || encoder.local_attention != 128
        {
            return Err(RuntimeFailure::UnsupportedPackage);
        }
        Ok(())
    }
}
