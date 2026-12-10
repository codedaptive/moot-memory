//! Native Candle runtime for the finders' GLiClass uni-encoder members.
//!
//! This intentionally implements the members' small exported ModernBERT graph.
//! In particular, segment embeddings are added before the embedding norm and
//! the model's label scorer is retained; the unused BGE label configuration is
//! never read.
//!
//! Prompt building, reserved markers, windowing, pooling spans and scoring are
//! the rules the Swift runtime shares (`GliclassPrompt.swift`, `GliclassPromptEncoder.swift`,
//! `GliclassWindow.swift`, `GliclassClassTokenPooling.swift` and `GliclassRuntimeBackend.swift`); the model call
//! sits behind `GliclassWindowScorer` so tests run with fixed logits. The shared
//! vectors are `Tests/Conformance/gliclass_prompt_ids_v1.json` and
//! `gliclass_selector_v1.json`.

mod candle_gliclass_scorer;
mod class_token_pooling;
mod classification_windows;
mod classification_windows_for;
#[cfg(test)]
mod complete_source_windows;
mod encoder_layer;
mod gliclass_config;
mod gliclass_model;
mod gliclass_model_forward;
mod gliclass_runtime_backend;
mod gliclass_runtime_backend_factory;
mod gliclass_runtime_shape;
mod gliclass_window;
mod gliclass_window_scorer;
mod gliclass_window_scorer_for_candle_gliclass_scorer;
mod inference_failure;
mod label_pool;
mod label_window;
mod load_prompt_tokenizer;
mod masks;
mod model_runtime_backend_for_gliclass_runtime_backend;
#[cfg(test)]
mod package_shape_config_tests;
mod projector;
mod prompt_ids;
mod reduce_window_scores;
mod reserved_marker;
mod reserved_markers;
mod token_ids;

pub use class_token_pooling::ClassTokenPooling;
pub use classification_windows::classification_windows;
pub use gliclass_runtime_backend::GliclassRuntimeBackend;
pub use gliclass_runtime_backend_factory::GliclassRuntimeBackendFactory;
pub use gliclass_runtime_shape::GliclassRuntimeShape;
pub use gliclass_window::GliclassWindow;
pub use gliclass_window_scorer::GliclassWindowScorer;
pub use label_pool::label_pool;
pub use label_window::label_window;
pub use load_prompt_tokenizer::load_prompt_tokenizer;
pub use prompt_ids::prompt_ids;
pub use reserved_marker::reserved_marker;
pub use reserved_markers::RESERVED_MARKERS;

pub(crate) use classification_windows_for::classification_windows_for;
pub(crate) use inference_failure::inference_failure;
pub(crate) use reduce_window_scores::reduce_window_scores;

// What `gliclass_config` and `gliclass_runtime_backend_factory` name through `super`.
use candle_gliclass_scorer::CandleGliclassScorer;
use gliclass_model::GliclassModel;
use token_ids::{LABEL_TOKEN_ID, PAD_TOKEN_ID, TEXT_TOKEN_ID};
