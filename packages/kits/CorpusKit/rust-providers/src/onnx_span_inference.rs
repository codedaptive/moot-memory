//! The span encoder's pooled inference on ONNX Runtime (RUST_ONNX_ENCODER_SPEC Part 2).
//!
//! The asset is the fp16 export of `tools/encoder-models/export-onnx.py`:
//! one graph per shape over shared weights, int32 `input_ids` and a float16
//! `attention_mask` of shape `[rows, length]`, the pad masked inside the
//! graph with a finite -1e4, and the pooled output `pooled` `[rows, dim]`
//! fp16 with the profile's pooling baked in, so nothing is reduced here.
//! Texts are tokenised over `vocab.txt`, planned onto the asset's shapes by
//! the `ShapeLadder`, padded with `[PAD]`
//! and mask 0, run one chunk per inference, and every vector is written
//! back to its text's index. An empty text has no vector (`vec![]`, the
//! `SpanInference` contract) and is never sent.

use std::path::Path;

use corpus_kit::encoder::{ComputePlacement, EncoderError, EncoderModelSpec, PlacementUnit, SpanInference};
use ort::value::Tensor;

use crate::onnx_graph_set::{default_cache_dir, read_f16_output, OnnxGraphSet};
use crate::onnx_tokenizer::OnnxTokenizer;
use crate::shape_ladder::InferenceShape;
use crate::span_encoder_factory::VOCABULARY_FILE_NAME;

/// The input and output names the export fixes.
pub const INPUT_IDS: &str = "input_ids";
pub const ATTENTION_MASK: &str = "attention_mask";
pub const POOLED: &str = "pooled";

/// ONNX Runtime pooled inference over a batch of texts.
pub struct OnnxSpanInference {
    graphs: OnnxGraphSet,
    tokenizer: OnnxTokenizer,
    dim: usize,
    model_id: String,
}

impl OnnxSpanInference {
    /// The artifact name under `model_dir` the manifest's `onnx_dir` entry
    /// carries for `spec`: `<model_dir>/<artifact>/` holds the graphs.
    pub fn artifact_name(spec: &EncoderModelSpec) -> String {
        artifact_name_for(&spec.model_id)
    }

    /// Load the graphs of `spec` from `model_dir/<artifact>/` with the
    /// tokenizer over `model_dir/vocab.txt`, on the requested `unit`
    /// (`OnnxGraphSet::open` falls back in the order neural-engine, gpu, cpu
    /// and reports it).
    ///
    /// Returns `ModelUnavailable` when the graph directory, a graph, the
    /// weights or the runtime library is missing, `LoadFailed` when the
    /// runtime refuses the asset, `DeadlineExceeded` when a load attempt
    /// did not return within `OnnxCallBounds::load`.
    pub fn load(spec: &EncoderModelSpec, model_dir: &Path, unit: PlacementUnit) -> Result<Self, EncoderError> {
        let artifact = Self::artifact_name(spec);
        let graphs = OnnxGraphSet::open(&model_dir.join(&artifact), &artifact, &spec.model_id, &default_cache_dir(), unit)?;
        let tokenizer = OnnxTokenizer::from_vocabulary(&model_dir.join(VOCABULARY_FILE_NAME), spec.max_sequence)
            .map_err(EncoderError::LoadFailed)?;
        Ok(Self { graphs, tokenizer, dim: spec.dim, model_id: spec.model_id.clone() })
    }

    /// The shapes the asset carries.
    pub fn shapes(&self) -> &[InferenceShape] {
        self.graphs.ladder().shapes()
    }

    /// One inference on the chunk's graph: pad `token_lists` onto `shape`,
    /// read `[rows, dim]` back and keep the real rows.
    fn run(&self, token_lists: &[&Vec<u32>], shape: InferenceShape) -> Result<Vec<Vec<f32>>, EncoderError> {
        let (ids, mask) = pad_chunk(token_lists, shape, self.tokenizer.pad_id());
        let ids = Tensor::from_array(([shape.rows, shape.length], ids))
            .map_err(|e| EncoderError::InferenceFailed(format!("{}: {e}", self.model_id)))?;
        let mask = Tensor::from_array(([shape.rows, shape.length], mask))
            .map_err(|e| EncoderError::InferenceFailed(format!("{}: {e}", self.model_id)))?;
        let (dim, model_id) = (self.dim, self.model_id.clone());
        let pooled = self.graphs.run(shape, ort::inputs![INPUT_IDS => ids, ATTENTION_MASK => mask], move |outputs| {
            read_f16_output(outputs, POOLED, &[shape.rows, dim], &model_id)
        })?;
        Ok((0..token_lists.len()).map(|row| pooled[row * self.dim..(row + 1) * self.dim].to_vec()).collect())
    }
}

/// The `[rows, length]` row-major `input_ids` (int32) and `attention_mask`
/// (fp16) of one chunk padded onto `shape`: real tokens then `pad_id` with
/// mask 0; the rows past the chunk all pad and all mask 0. A list that is
/// empty (text with no tokens) is a real row of masked pad, so every row has
/// a position for the model to read.
pub fn pad_chunk(token_lists: &[&Vec<u32>], shape: InferenceShape, pad_id: u32) -> (Vec<i32>, Vec<half::f16>) {
    let mut ids = vec![pad_id as i32; shape.cells()];
    let mut mask = vec![half::f16::ZERO; shape.cells()];
    for (row, tokens) in token_lists.iter().enumerate() {
        let base = row * shape.length;
        for (i, &token) in tokens.iter().enumerate() {
            ids[base + i] = token as i32;
            mask[base + i] = half::f16::ONE;
        }
    }
    (ids, mask)
}

/// The export's artifact name for a model id: `ArcticEmbedS` for
/// `arctic-embed-s-w60`. Other span encoders are named as the manifests
/// record them when they are exported.
pub fn artifact_name_for(model_id: &str) -> String {
    match model_id {
        "arctic-embed-s-w60" => "ArcticEmbedS".to_string(),
        "ms-marco-minilm-l6-cross-v1" => "MsMarcoMinilmL6CrossV1".to_string(),
        other => other.to_string(),
    }
}

impl SpanInference for OnnxSpanInference {
    fn pooled_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EncoderError> {
        let mut out = vec![Vec::new(); texts.len()];
        let mut live: Vec<(usize, Vec<u32>)> = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            if !text.is_empty() {
                let tokens = self.tokenizer.encode(text).map_err(EncoderError::InferenceFailed)?;
                live.push((index, tokens));
            }
        }
        let vectors = self.graphs.ladder().run_planned(&live, |item| item.1.len(), |chunk, shape| {
            let lists: Vec<&Vec<u32>> = chunk.iter().map(|item| &item.1).collect();
            self.run(&lists, shape)
        })?;
        for ((index, _), vector) in live.into_iter().zip(vectors) {
            out[index] = vector;
        }
        Ok(out)
    }

    fn compute_placement(&self) -> Option<ComputePlacement> {
        Some(self.graphs.placement())
    }
}
