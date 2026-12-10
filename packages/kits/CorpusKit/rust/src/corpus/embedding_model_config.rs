// embedding_model_config.rs: `EmbeddingModelConfig`, the embedding model a `Corpus` is built on.

use super::*;

/// The embedding model a `Corpus` is built on. `RandomIndexing`, `Lsa` and
/// `CandleNL` carry a provider the caller has already built. `Deterministic`
/// carries nothing: the kit builds it. The kit owns FNV-1a tokenization and the
/// FloatSimHash projection; the provider owns any model pass. No model weights
/// are bundled and no ML-runtime crate is linked.
///
/// Use `Deterministic` (the default) for tests and offline contexts.
/// Use `RandomIndexing` for a self-contained distributional provider
/// that captures co-occurrence semantics from the estate's own content.
#[derive(Default)]
pub enum EmbeddingModelConfig {
    /// Deterministic hash embedding — no model bundle required.
    ///
    /// Uses FNV-1a 64-bit hashing through FloatSimHash with a fixed seed.
    /// Consistent across calls, but not semantically meaningful. Suitable for
    /// tests and offline use.
    #[default]
    Deterministic,

    /// Random Indexing distributional-semantics provider.
    ///
    /// The caller constructs and trains a `RandomIndexingProvider` from
    /// `corpus-kit-providers`, then wraps it in a `Box<dyn EmbeddingProvider>`
    /// and passes it here. The trained provider is self-contained: it
    /// requires no host inference seam, no CoreML model bundle, and no
    /// ML-runtime crate. Distributional co-occurrence semantics are captured
    /// from the estate's own content during training.
    ///
    /// The provider state (the trained vocabulary) is built by the caller before
    /// the Corpus is opened, so the case carries the built provider.
    ///
    /// See `RandomIndexingProvider` in `corpus-kit-providers` for the full training API.
    ///
    /// Carries a `Box<dyn TrainableEmbeddingBasis>` rather than a bare
    /// `Box<dyn EmbeddingProvider>`: a trained distributional
    /// provider IS an embedding provider (supertrait) and additionally exposes
    /// the trainable-basis seam, so `reconstruct` can route a basis blob back
    /// to it with no downcast.
    RandomIndexing { provider: Box<dyn TrainableEmbeddingBasis> },

    /// LSA (Latent Semantic Analysis) distributional-semantics provider.
    ///
    /// The caller constructs and trains an `LsaProvider` (term-document matrix +
    /// deterministic Jacobi SVD truncated to k dimensions) and passes it here.
    ///
    /// See `LsaProvider` in `corpus-kit-providers`.
    ///
    /// Carries a `Box<dyn TrainableEmbeddingBasis>`.
    Lsa { provider: Box<dyn TrainableEmbeddingBasis> },

    /// Candle NL in-process inference provider (all-MiniLM-L6-v2, 384-dim).
    ///
    /// The caller loads a `CandleNLProvider` from `corpus-kit-providers`
    /// (requires model weights on disk, in a directory the caller names)
    /// and passes it here as a `Box<dyn EmbeddingProvider>`.
    /// No host inference seam is needed — the provider carries its own BERT
    /// model weights via the `candle` ML crate.
    ///
    /// Unlike the distributional cases, this provider is NOT trainable: it
    /// carries fixed model weights and produces embeddings without any
    /// corpus-specific training pass.
    CandleNL { provider: Box<dyn EmbeddingProvider> },
}
