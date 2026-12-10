//! The cross encoder's pair-logit inference on ONNX Runtime (RUST_ONNX_ENCODER_SPEC Part 2).
//!
//! The asset is the fp16 export of `export-onnx.py --kind cross-encoder`:
//! one graph per shape over shared weights, int32 `input_ids` and
//! `token_type_ids` and a float16 `attention_mask` of shape `[rows, length]`,
//! the pad masked inside the graph with a finite -1e4, and the classifier's
//! own pooler and head inside, returning `logits` `[rows]` fp16. Pairs are
//! tokenised `[CLS] query [SEP] span [SEP]` over `vocab.txt`, planned onto
//! the asset's shapes by the `ShapeLadder`, padded with `[PAD]`, mask 0 and
//! segment 0, run one chunk per inference, and every logit is written back
//! to its span's index.

use std::path::Path;

use corpus_kit::encoder::{ComputePlacement, CrossEncoderProfile, EncoderError, PairInference, PlacementUnit};
use ort::value::Tensor;

use crate::onnx_graph_set::{default_cache_dir, read_f16_output, OnnxGraphSet};
use crate::onnx_span_inference::{artifact_name_for, ATTENTION_MASK, INPUT_IDS};
use crate::onnx_tokenizer::{OnnxTokenizer, PairTokens};
use crate::shape_ladder::InferenceShape;
use crate::span_encoder_factory::VOCABULARY_FILE_NAME;

/// The names the cross-encoder export adds to the span encoder's.
pub const TOKEN_TYPE_IDS: &str = "token_type_ids";
pub const LOGITS: &str = "logits";

/// ONNX Runtime pair-logit inference over text pairs.
pub struct OnnxPairInference {
    graphs: OnnxGraphSet,
    tokenizer: OnnxTokenizer,
    model_id: String,
}

impl OnnxPairInference {
    /// Load the graphs of `profile` from `model_dir/<artifact>/` with the
    /// pair tokenizer over `model_dir/vocab.txt`, truncating at
    /// `profile.max_sequence`, on the requested `unit` (`OnnxGraphSet::open`
    /// falls back in the order neural-engine, gpu, cpu and reports it).
    /// A load attempt that does not return within `OnnxCallBounds::load` is
    /// `DeadlineExceeded`.
    pub fn load(profile: &CrossEncoderProfile, model_dir: &Path, unit: PlacementUnit) -> Result<Self, EncoderError> {
        let artifact = artifact_name_for(&profile.model_id);
        let graphs = OnnxGraphSet::open(&model_dir.join(&artifact), &artifact, &profile.model_id, &default_cache_dir(), unit)?;
        let tokenizer = OnnxTokenizer::from_vocabulary(&model_dir.join(VOCABULARY_FILE_NAME), profile.max_sequence)
            .map_err(EncoderError::LoadFailed)?;
        Ok(Self { graphs, tokenizer, model_id: profile.model_id.clone() })
    }

    /// The shapes the asset carries.
    pub fn shapes(&self) -> &[InferenceShape] {
        self.graphs.ladder().shapes()
    }

    /// The tokenised pair, for tests of the tokenizer's form.
    pub fn encode_pair(&self, query: &str, span: &str) -> Result<PairTokens, EncoderError> {
        self.tokenizer.encode_pair(query, span).map_err(EncoderError::InferenceFailed)
    }

    fn run(&self, pairs: &[&PairTokens], shape: InferenceShape) -> Result<Vec<f32>, EncoderError> {
        let (ids, mask, types) = pad_pairs(pairs, shape, self.tokenizer.pad_id());
        let to_tensor = |values: Vec<i32>| {
            Tensor::from_array(([shape.rows, shape.length], values))
                .map_err(|e| EncoderError::InferenceFailed(format!("{}: {e}", self.model_id)))
        };
        let ids = to_tensor(ids)?;
        let types = to_tensor(types)?;
        let mask = Tensor::from_array(([shape.rows, shape.length], mask))
            .map_err(|e| EncoderError::InferenceFailed(format!("{}: {e}", self.model_id)))?;
        let model_id = self.model_id.clone();
        let logits = self.graphs.run(
            shape,
            ort::inputs![INPUT_IDS => ids, ATTENTION_MASK => mask, TOKEN_TYPE_IDS => types],
            move |outputs| read_f16_output(outputs, LOGITS, &[shape.rows], &model_id),
        )?;
        Ok(logits[..pairs.len()].to_vec())
    }
}

/// The `[rows, length]` row-major `input_ids`, `attention_mask` and
/// `token_type_ids` of one chunk of pairs padded onto `shape`: real tokens
/// then `pad_id` with mask 0 and segment 0; the rows past the chunk all pad.
pub fn pad_pairs(pairs: &[&PairTokens], shape: InferenceShape, pad_id: u32) -> (Vec<i32>, Vec<half::f16>, Vec<i32>) {
    let mut ids = vec![pad_id as i32; shape.cells()];
    let mut mask = vec![half::f16::ZERO; shape.cells()];
    let mut types = vec![0i32; shape.cells()];
    for (row, pair) in pairs.iter().enumerate() {
        let base = row * shape.length;
        for (i, &token) in pair.ids.iter().enumerate() {
            ids[base + i] = token as i32;
            mask[base + i] = half::f16::ONE;
            types[base + i] = pair.type_ids.get(i).copied().unwrap_or(0) as i32;
        }
    }
    (ids, mask, types)
}

impl PairInference for OnnxPairInference {
    fn backend(&self) -> &str {
        "onnx"
    }

    fn logits(&self, query: &str, spans: &[&str]) -> Result<Vec<f32>, EncoderError> {
        let pairs: Vec<PairTokens> = spans
            .iter()
            .map(|span| self.tokenizer.encode_pair(query, span).map_err(EncoderError::InferenceFailed))
            .collect::<Result<_, _>>()?;
        self.graphs.ladder().run_planned(&pairs, |pair| pair.ids.len(), |chunk, shape| self.run(chunk, shape))
    }

    fn compute_placement(&self) -> Option<ComputePlacement> {
        Some(self.graphs.placement())
    }
}
