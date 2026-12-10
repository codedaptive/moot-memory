//! `cross-encoder-judge-v1` on `onnx`: an NLI cross-encoder that scores the
//! lab's JSON claim against each premise chunk of the span, rendered as
//! `cross-encoder-nli-chunkmax-v2` (`cross_encoder_judge_text`), and returns
//! the maximum P(true).
//!
//! - The tokenizer is the package's `tokenizer.json` through the `tokenizers`
//!   crate, accepted only in the one shape the lab's packages have
//!   (`CrossEncoderTokenizer::load`) and with the file's own truncation and
//!   padding cleared, so every count is the lab's
//!   `encode(text, add_special_tokens=False)`.
//! - The model emits P(true) itself (`CrossEncoderScorer`); the product's
//!   scorer is `onnx_cross_encoder::OnnxCrossEncoder` over `model.onnx`.
//!
//! Swift twin: `CrossEncoderJudge` / `CoreAICrossEncoderScorer`
//! (`Sources/FactExtractionKitProviders/CrossEncoderJudge.swift`).
pub use crate::cross_encoder_scorer::CrossEncoderScorer;

mod cross_encoder_judge_impl;
mod cross_encoder_tokenizer;
mod fact_judge_for_cross_encoder_judge;
mod tokenizer_shape;

pub use cross_encoder_judge_impl::CrossEncoderJudge;
pub use cross_encoder_tokenizer::CrossEncoderTokenizer;
