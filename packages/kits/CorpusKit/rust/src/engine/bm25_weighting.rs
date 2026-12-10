//! BM25 as one impact weighting for the inverted index.
//!
//! The float BM25 math runs once at index build time; the resulting impacts
//! are quantized (round-half-to-even, QUANT_SCALE=100) and stored as i32.
//! The query path is pure integer thereafter.

mod bm25_parameters;
mod bm25_weighting_impl;
mod quantize_impact;
mod term_freq_table;

// The unit tests (`tests.rs`) reach these through `use super::*`.
#[cfg(test)]
use crate::engine::inverted_index::QUANT_SCALE;
#[cfg(test)]
use std::collections::HashMap;

pub use bm25_parameters::BM25Parameters;
pub use quantize_impact::quantize_impact;
pub use term_freq_table::TermFreqTable;

// MARK: — BM25Weighting

/// BM25 weighting: build an `InvertedIndex` with quantized BM25 impacts.
pub struct BM25Weighting;

#[cfg(test)]
mod tests;
