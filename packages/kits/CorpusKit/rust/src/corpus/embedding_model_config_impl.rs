// embedding_model_config_impl.rs: `impl EmbeddingModelConfig`: trainability and basis reconstruction.

use super::*;

impl EmbeddingModelConfig {
    /// Whether this model's provider can be trained on a corpus and
    /// reconstructed from a serialized basis.
    ///
    /// True only for the distributional cases (RI/LSA), which carry a
    /// `Box<dyn TrainableEmbeddingBasis>`. The deterministic and
    /// CandleNL cases carry no trainable basis.
    ///
    /// Pure capability check; it changes no runtime behaviour.
    pub fn is_trainable(&self) -> bool {
        matches!(
            self,
            EmbeddingModelConfig::RandomIndexing { .. }
                | EmbeddingModelConfig::Lsa { .. }
        )
    }

    /// Reconstruct the provider for this model from a serialized basis blob.
    ///
    /// Dispatched by the enum case. The distributional cases carry a
    /// `Box<dyn TrainableEmbeddingBasis>`, so reconstruction routes through that
    /// trait object's `reconstruct_basis` — which delegates to the right concrete
    /// type's `from_serialized_basis` without core naming it.
    ///
    /// The deterministic case and the stateless CandleNL case have
    /// no trained basis to restore and return `CorpusKitError::NotTrainable`
    /// rather than panicking or returning a wrong provider.
    ///
    /// - `basis`: the serialized basis blob (from `serialize_basis`).
    /// - Returns a reconstructed `Box<dyn EmbeddingProvider>`, or
    ///   `CorpusKitError::NotTrainable` / `CorpusKitError::DecodingFailure`.
    pub fn reconstruct(
        &self,
        basis: &[u8],
    ) -> Result<Box<dyn EmbeddingProvider>, CorpusKitError> {
        match self {
            EmbeddingModelConfig::RandomIndexing { provider }
            | EmbeddingModelConfig::Lsa { provider } => provider.reconstruct_basis(basis),
            // CandleNL carries fixed model weights loaded at provider
            // construction time; there is no corpus-trained basis to
            // reconstruct. See `is_trainable`.
            EmbeddingModelConfig::Deterministic
            | EmbeddingModelConfig::CandleNL { .. } => Err(CorpusKitError::NotTrainable(
                "embedding model is not a trainable-basis provider; reconstruction \
                 from a serialized basis is only supported for RI/LSA"
                    .to_string(),
            )),
        }
    }
}
