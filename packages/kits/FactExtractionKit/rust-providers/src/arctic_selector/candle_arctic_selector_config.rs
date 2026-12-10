//! `CandleArcticSelector`'s load of a finder member, and the model files both loads check.
use super::manifest::Manifest;
use super::selector_tokenizer::selector_tokenizer;
use super::{ArcticMemberManifest, CandleArcticSelector, ARCTIC_MEMBER_ARCHITECTURE};
use candle_transformers::models::bert::Config;
use std::{path::Path, sync::Mutex};
use tokenizers::Tokenizer;

impl CandleArcticSelector {
    /// Loads a finder member directory (`member_manifest.json`,
    /// `model.safetensors`, `config.json`, `tokenizer.json`): its single
    /// multilabel `categories` head, read at the member's temperature.
    pub fn load_member(directory: &Path) -> Result<Self, String> {
        let member = ArcticMemberManifest::load(directory)?;
        let manifest = Manifest {
            schema_version: 1,
            architecture: member.architecture,
            template_sha256: String::new(),
            head_hidden_size: member.head_hidden_size,
            heads: member.heads,
            threshold: None,
            top_k: None,
            temperature: member.temperature,
        };
        Self::load_weights_config(directory, manifest, member.sequence_lengths)
    }
    /// The weights must exist and the tokenizer must load. The encoder covers
    /// every listed size; a finder member also requires a BERT config.
    pub(super) fn load_weights_config(directory: &Path, manifest: Manifest, sequence_lengths: Vec<usize>) -> Result<Self, String> {
        if !directory.join("model.safetensors").is_file() {
            return Err("selector package weights absent".into());
        }
        let config_bytes = std::fs::read(directory.join("config.json")).map_err(|e| e.to_string())?;
        let member = manifest.architecture == ARCTIC_MEMBER_ARCHITECTURE;
        if member {
            validate_member_model_type(&config_bytes)?;
        }
        let config: Config = serde_json::from_slice(&config_bytes).map_err(|e| e.to_string())?;
        let required_positions = sequence_lengths.last().copied().ok_or("invalid Arctic finder member")?;
        if config.max_position_embeddings < required_positions {
            return Err(if member {
                format!("invalid Arctic finder member: requires {required_positions} position embeddings")
            } else {
                "selector requires 512 position embeddings".into()
            });
        }
        let tokenizer = selector_tokenizer(
            Tokenizer::from_file(directory.join("tokenizer.json")).map_err(|e| e.to_string())?,
        )?;
        Ok(Self {
            directory: directory.into(),
            manifest,
            tokenizer,
            config,
            sequence_lengths,
            loaded: Mutex::new(None),
        })
    }
}

fn validate_member_model_type(bytes: &[u8]) -> Result<(), String> {
    let config: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if let Some(model_type) = config.get("model_type") {
        if model_type.as_str() != Some("bert") {
            return Err(format!("invalid Arctic finder member: model_type {model_type}"));
        }
    }
    Ok(())
}
