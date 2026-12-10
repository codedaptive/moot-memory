//! The compute ladder for the candle fact-chain models (the Bonsai judges, the
//! GLiClass finder members, the NuExtract Tiny): every model has a GPU
//! fallback, and every fallback is recorded. It walks ModelRuntimeKit's
//! ladder (`load_on_ladder`, FACTEXTRACTIONKIT_SPEC § The compute ladder).
//!
//! candle has no Neural Engine backend, so this port's rungs are the GPU
//! (Metal device 0 on macOS; no GPU backend elsewhere) and the CPU. A load
//! that prefers the engine starts at the GPU, recorded as a fallback whose
//! reason says the port has no engine backend; that placement's log line is
//! the one line saying so. Each rung is a fresh load on its device: a Metal
//! device that cannot be made, or a model that does not load on it, moves the
//! load to the CPU. The placement is recorded in a `ModelPlacements`
//! (`ModelPlacements::shared()` unless the caller passes its own) and logged
//! once per load on stderr.

mod available_units;
mod load;
mod load_recording;
/// Swift twin: `CoreAIComputeLadderTests`.
#[cfg(test)]
mod compute_ladder_tests;

pub use available_units::available_units;
pub use load::load;
pub use load_recording::load_recording;
