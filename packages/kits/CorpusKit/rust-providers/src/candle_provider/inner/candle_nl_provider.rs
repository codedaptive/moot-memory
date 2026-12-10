//! `CandleNLProvider`: the struct, its loads and its thread-safety marks. The
//! forward pass and the trait impls are in `candle_nl_provider/`.

use candle_core::Device;
use candle_nn::VarBuilder;
use candle_transformers::models::bert::{BertModel, Config, DTYPE};
use corpus_kit::encoder::Pooling;
use std::path::Path;
use tokenizers::Tokenizer;

use super::span_tokenizer::span_tokenizer;
use super::CANDLE_NL_PROJECTION_SEED;

mod embedding_provider;
mod forward_batch;
mod span_inference;

/// BERT positional-embedding ceiling. Inputs longer than this are
/// truncated (MiniLM config `max_position_embeddings = 512`).
const MAX_TOKENS: usize = 512;

/// All-MiniLM-L6-v2 provider backed by Candle in-process BERT inference.
///
/// Load with [`CandleNLProvider::load`]; then pass as
/// `EmbeddingModelConfig::CandleNL { provider: Box::new(provider) }`.
///
/// # Thread safety
///
/// `Send + Sync` because candle CPU tensors are Arc-based and
/// read-only after model load. The tokenizer crate's `Tokenizer` is
/// likewise read-only after load. No shared mutable state.
pub struct CandleNLProvider {
    model: BertModel,
    tokenizer: Tokenizer,
    device: Device,
    projection_seed: u64,
    pooling: Pooling,
}

impl CandleNLProvider {
    /// Load the provider from a local directory containing
    /// `config.json`, `tokenizer.json`, and `model.safetensors`.
    ///
    /// The load path is purely local: no network I/O. The caller places
    /// the weights in `model_dir` (pinned revision
    /// `1110a243fdf4706b3f48f1d95db1a4f5529b4d41`, Apache-2.0).
    ///
    /// Returns `Err` when any asset is absent or malformed. The caller
    /// should fall back to the default ensemble when weights are absent
    /// (e.g. on first-install or CI runners without the model volume).
    ///
    /// See the `candle_provider` module doc for the tokenizer-padding override and the throughput note.
    pub fn load(model_dir: &Path) -> Result<Self, String> {
        Self::load_with_seed(model_dir, CANDLE_NL_PROJECTION_SEED)
    }

    /// Load with an explicit projection seed. Intended for tests only;
    /// production callers use [`CandleNLProvider::load`] to keep the
    /// seed byte-identical to the constant.
    pub fn load_with_seed(model_dir: &Path, projection_seed: u64) -> Result<Self, String> {
        Self::load_inner(model_dir, projection_seed, MAX_TOKENS, Pooling::Mean)
    }

    /// Load for a span-encoder registry row: same assets and seed as
    /// `load`, truncation at `max_tokens` (the row's `max_sequence`, 256
    /// for the floor model) instead of the positional ceiling, so spans
    /// longer than the model card's limit are cut where the card says,
    /// not at 512. Values outside `1..=MAX_TOKENS` are clamped.
    pub fn load_with_max_tokens(model_dir: &Path, max_tokens: usize) -> Result<Self, String> {
        Self::load_with_max_tokens_and_pooling(model_dir, max_tokens, Pooling::Mean)
    }

    /// Registry-driven span-encoder load. Existing provider entry points
    /// remain mean-pooled; the span factory uses this entry point so a
    /// `.cls` registry row receives the first token rather than a silent
    /// masked mean.
    pub fn load_with_max_tokens_and_pooling(
        model_dir: &Path,
        max_tokens: usize,
        pooling: Pooling,
    ) -> Result<Self, String> {
        Self::load_inner(
            model_dir,
            CANDLE_NL_PROJECTION_SEED,
            max_tokens.clamp(1, MAX_TOKENS),
            pooling,
        )
    }

    fn load_inner(
        model_dir: &Path,
        projection_seed: u64,
        max_tokens: usize,
        pooling: Pooling,
    ) -> Result<Self, String> {
        let device = Device::Cpu;

        let config_path = model_dir.join("config.json");
        let config: Config = serde_json::from_str(
            &std::fs::read_to_string(&config_path)
                .map_err(|e| format!("reading {}: {e}", config_path.display()))?,
        )
        .map_err(|e| format!("parsing config.json: {e}"))?;

        let tokenizer = span_tokenizer(model_dir, max_tokens)?;

        let weights_path = model_dir.join("model.safetensors");
        if !weights_path.exists() {
            return Err(format!(
                "model weights absent at {}: place model.safetensors in the model directory the caller names",
                weights_path.display()
            ));
        }
        // SAFETY: mmap of a local file that was just confirmed to exist.
        // Standard candle loading path for safetensors weights.
        let vb = unsafe {
            VarBuilder::from_mmaped_safetensors(&[&weights_path], DTYPE, &device)
                .map_err(|e| format!("mmap safetensors at {}: {e}", weights_path.display()))?
        };
        let model =
            BertModel::load(vb, &config).map_err(|e| format!("building BertModel: {e}"))?;

        Ok(Self {
            model,
            tokenizer,
            device,
            projection_seed,
            pooling,
        })
    }

    /// True when the three required asset files are present in `model_dir`.
    ///
    /// Check before calling `load` when you want a user-friendly absent-asset
    /// message rather than the load error. `load` is still authoritative: an
    /// asset being present does not guarantee it is valid.
    pub fn assets_present(model_dir: &Path) -> bool {
        ["config.json", "tokenizer.json", "model.safetensors"]
            .iter()
            .all(|f| model_dir.join(f).exists())
    }
}

// SAFETY: BertModel holds only CPU tensors (Arc-based) and is read-only
// after load. Tokenizer is likewise read-only. Both are safe to share
// across threads.
unsafe impl Send for CandleNLProvider {}
unsafe impl Sync for CandleNLProvider {}
