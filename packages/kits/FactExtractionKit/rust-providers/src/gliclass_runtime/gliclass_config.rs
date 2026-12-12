use std::path::Path;

use model_runtime_kit::RuntimeFailure;
use serde::Deserialize;

use super::{ClassTokenPooling, GliclassRuntimeShape, PromptTokens};

#[derive(Debug, Deserialize)]
pub(super) struct GliclassConfig {
    pub(super) architecture_type: String,
    pub(super) class_token_index: u32,
    pub(super) text_token_index: u32,
    pub(super) pad_token_id: Option<u32>,
    pub(super) hidden_size: usize,
    pub(super) max_num_classes: usize,
    #[serde(default)]
    pub(super) use_segment_embeddings: bool,
    pub(super) class_token_pooling: Option<String>,
    #[serde(default = "default_scorer")]
    pub(super) scorer_type: String,
    #[serde(default = "default_scorer_num_heads")]
    pub(super) scorer_num_heads: usize,
    #[serde(default = "default_scorer_mlp_hidden_size")]
    pub(super) scorer_mlp_hidden_size: usize,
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

fn default_scorer() -> String { "simple".into() }
fn default_scorer_num_heads() -> usize { 16 }
fn default_scorer_mlp_hidden_size() -> usize { 1024 }

impl GliclassConfig {
    pub(super) fn admit(
        path: &Path,
        shape: &GliclassRuntimeShape,
        text_features: bool,
        tokens: &PromptTokens,
    ) -> Result<Self, RuntimeFailure> {
        let bytes = std::fs::read(path).map_err(|_| RuntimeFailure::AssetMismatch)?;
        let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| RuntimeFailure::AssetMismatch)?;
        if value["extract_text_features"].as_bool().unwrap_or(false) != text_features {
            return Err(RuntimeFailure::UnsupportedPackage);
        }
        let config: Self = serde_json::from_value(value).map_err(|_| RuntimeFailure::AssetMismatch)?;
        config.validate(shape, text_features, tokens)?;
        Ok(config)
    }

    pub(super) fn validate(
        &self,
        shape: &GliclassRuntimeShape,
        text_features: bool,
        tokens: &PromptTokens,
    ) -> Result<(), RuntimeFailure> {
        if self.encoder_fits(shape) && self.head_fits(text_features) && self.ids_fit(tokens) {
            Ok(())
        } else {
            Err(RuntimeFailure::UnsupportedPackage)
        }
    }

    fn encoder_fits(&self, shape: &GliclassRuntimeShape) -> bool {
        let encoder = &self.encoder_config;
        self.architecture_type == "uni-encoder"
            && [384,768,1024].contains(&self.hidden_size)
            && self.max_num_classes == shape.label_capacity
            && [50_370,50_371,256003].contains(&encoder.vocab_size)
            && encoder.hidden_size == self.hidden_size
            && [(384,10,6,576),(768,22,12,1152),(1024,28,16,2624),(384,22,6,1152)].contains(&(encoder.hidden_size,encoder.num_hidden_layers,encoder.num_attention_heads,encoder.intermediate_size))
            && self.class_token_pooling.as_deref().is_none_or(|pooling| pooling == match shape.class_token_pooling {
                ClassTokenPooling::First => "first",
                ClassTokenPooling::Average => "average",
            })
            && !(self.normalize_features || self.layer_wise || self.squeeze_layers)
            && encoder.max_position_embeddings >= shape.sequence_length
            && encoder.global_attn_every_n_layers == 3
            && encoder.local_attention == 128
    }

    fn head_fits(&self, text_features: bool) -> bool {
        if self.extract_text_features != text_features {
            return false;
        }
        match (text_features, self.scorer_type.as_str()) {
            (true, "cross-attn") => {
                self.scorer_num_heads > 0
                    && self.hidden_size % self.scorer_num_heads == 0
                    && self.scorer_mlp_hidden_size > 0
                    && self.scorer_mlp_hidden_size % 2 == 0
            }
            (false, "mlp" | "simple") => true,
            _ => false,
        }
    }

    fn ids_fit(&self, tokens: &PromptTokens) -> bool {
        self.class_token_index == tokens.label
            && self.text_token_index == tokens.separator
            && self.pad_token_id.is_none_or(|pad| pad == tokens.pad)
    }
}
