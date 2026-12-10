//! The candle pair scorer's pieces, compiled only with the `candle` feature.

mod candle_pair_scorer;
mod encode_pair;
mod pair_tokenizer;
mod required_files;

pub use candle_pair_scorer::CandlePairScorer;
pub use encode_pair::encode_pair;
pub use pair_tokenizer::pair_tokenizer;
pub use required_files::REQUIRED_FILES;
