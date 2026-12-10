//! Candle-backed NuExtract 1.5 inference owned by the worker binary.

mod candle_nu_extract;
mod candle_nu_extract_extract;
mod candle_nu_extract_generate;
mod first_json_object;
mod parse_first_json_object;
mod quantized_model;
mod raw_batch;
mod raw_fact;
#[cfg(test)]
mod tests;

pub use candle_nu_extract::CandleNuExtract;
pub use first_json_object::first_json_object;
