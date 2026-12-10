//! Candle-backed pair-logit inference for the cross encoder.
//!
//! Loads a BERT sequence classifier (`BertForSequenceClassification`) from
//! the fixed HF file triple `config.json` + `tokenizer.json` +
//! `model.safetensors`, tokenizes every (query, span) pair with the
//! `tokenizers` crate's pair encode (longest-first truncation) and returns
//! one relevance logit per pair: `classifier(tanh(pooler(hidden[CLS])))`.
//!
//! The classifier head is not part of `candle_transformers`' `BertModel`,
//! so the pooler dense and the classifier linear are read from the same
//! safetensors under their HF names (`bert.pooler.dense`, `classifier`).
//!
//! Gated behind the `candle` feature exactly like `CandleNLProvider`.

#[cfg(feature = "candle")]
mod inner;

#[cfg(feature = "candle")]
pub use inner::{encode_pair, pair_tokenizer, CandlePairScorer, REQUIRED_FILES};
