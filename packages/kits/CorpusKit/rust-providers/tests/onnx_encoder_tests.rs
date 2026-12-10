//! The ONNX Runtime encoder seams (RUST_ONNX_ENCODER_SPEC Part 6).
//!
//! The pure parts run everywhere: padding a chunk onto its shape, the
//! tokenizer's form over a small vocabulary, the artifact names, and the
//! factories' refusals (a missing asset or runtime is `ModelUnavailable`;
//! `candle` is chosen only explicitly). The ignored graph tests require the
//! exported assets and runtime library:
//!
//! `MOOT_ONNX_ENCODER_ASSETS=<dir>` where `<dir>/arctic-embed-s-w60/` and
//! `<dir>/ms-marco-minilm-l6-cross-v1/` each hold `vocab.txt` and the
//! artifact's graph directory (`ArcticEmbedS/`, `MsMarcoMinilmL6CrossV1/`),
//! and `ORT_DYLIB_PATH=<libonnxruntime>`. Running them explicitly asserts
//! these prerequisites before loading a graph.

#![cfg(feature = "onnx")]

mod artifact_names_and_refusals;
mod live_graphs;
mod padding;
mod support;
mod tokenizer;
