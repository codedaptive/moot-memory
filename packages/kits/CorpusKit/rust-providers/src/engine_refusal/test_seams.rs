//! Test-only seams onto private `engine_refusal` functions, one per file.
mod read_with_canary_within;
mod logging_switched_off;

pub use read_with_canary_within::read_with_canary_within;
pub use logging_switched_off::logging_switched_off;
