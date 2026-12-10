//! The candle provider's pieces, compiled only with the `candle` feature.

mod candle_nl_projection_seed;
mod candle_nl_provider;
mod dimension;
mod model_id;
mod model_version;
mod span_tokenizer;

pub use candle_nl_projection_seed::CANDLE_NL_PROJECTION_SEED;
pub use candle_nl_provider::CandleNLProvider;
pub use dimension::DIMENSION;
pub use model_id::MODEL_ID;
pub use model_version::MODEL_VERSION;
pub use span_tokenizer::span_tokenizer;
