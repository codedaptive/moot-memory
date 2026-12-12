//! `GliclassModel`: the members' exported ModernBERT graph, and its load.
use super::cross_attn_scorer::CrossAttnScorer;
use super::encoder_layer::EncoderLayer;
use super::gliclass_config::GliclassConfig;
use super::projector::Projector;
use candle_nn::{embedding, layer_norm_no_bias, linear, Embedding, LayerNorm, Linear, VarBuilder};

pub(super) struct GliclassModel {
    pub(super) token_embeddings: Embedding,
    pub(super) segment_embeddings: Option<Embedding>,
    pub(super) embedding_norm: LayerNorm,
    pub(super) layers: Vec<EncoderLayer>,
    pub(super) final_norm: LayerNorm,
    pub(super) text_projector: Projector,
    pub(super) classes_projector: Projector,
    pub(super) scorer: GliclassScorer,
    pub(super) heads: usize,
    pub(super) local_radius: usize,
    pub(super) global_theta: f64,
    pub(super) local_theta: f64,
    pub(super) max_positions: usize,
    pub(super) norm_eps: f64,
}

pub(super) enum GliclassScorer {
    Simple,
    Mlp(Linear, Linear, Linear),
    CrossAttn(CrossAttnScorer),
}

impl GliclassModel {
    pub(super) fn load(
        vb: VarBuilder<'_>,
        config: &GliclassConfig,
    ) -> candle_core::Result<Self> {
        let root = vb.pp("model");
        let encoder = &config.encoder_config;
        let token_embeddings = embedding(
            encoder.vocab_size,
            encoder.hidden_size,
            root.pp("encoder_model.embeddings.tok_embeddings"),
        )?;
        let segment_embeddings = if config.use_segment_embeddings {Some(embedding(3, encoder.hidden_size, root.pp("segment_embeddings"))?)}else{None};
        let embedding_norm = layer_norm_no_bias(
            encoder.hidden_size,
            encoder.layer_norm_eps,
            root.pp("encoder_model.embeddings.norm"),
        )?;
        let mut layers = Vec::with_capacity(encoder.num_hidden_layers);
        for index in 0..encoder.num_hidden_layers {
            layers.push(EncoderLayer::load(
                root.pp(format!("encoder_model.layers.{index}")),
                encoder.hidden_size,
                encoder.intermediate_size,
                encoder.layer_norm_eps,
            )?);
        }
        let final_norm = layer_norm_no_bias(
            encoder.hidden_size,
            encoder.layer_norm_eps,
            root.pp("encoder_model.final_norm"),
        )?;
        let text_projector = Projector::load(root.pp("text_projector"), encoder.hidden_size)?;
        let classes_projector = Projector::load(root.pp("classes_projector"), encoder.hidden_size)?;
        let scorer = match config.scorer_type.as_str() {
            "mlp" => GliclassScorer::Mlp(
                linear(encoder.hidden_size * 2, 256, root.pp("scorer.mlp.0"))?,
                linear(256, 128, root.pp("scorer.mlp.2"))?,
                linear(128, 1, root.pp("scorer.mlp.4"))?,
            ),
            "cross-attn" => GliclassScorer::CrossAttn(CrossAttnScorer::load(
                root.pp("scorer"),
                config.hidden_size,
                config.scorer_num_heads,
                config.scorer_mlp_hidden_size,
            )?),
            _ => GliclassScorer::Simple,
        };
        Ok(Self {
            token_embeddings,
            segment_embeddings,
            embedding_norm,
            layers,
            final_norm,
            text_projector,
            classes_projector,
            scorer,
            heads: encoder.num_attention_heads,
            // ModernBERT defines local_attention as the total window width.
            // The reference eager/SDPA mask uses distance <= width / 2.
            local_radius: encoder.local_attention / 2,
            global_theta: encoder.global_rope_theta,
            local_theta: encoder.local_rope_theta,
            max_positions: encoder.max_position_embeddings,
            norm_eps: encoder.layer_norm_eps,
        })
    }
}
