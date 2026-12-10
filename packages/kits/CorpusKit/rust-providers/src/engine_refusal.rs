//! The Neural Engine rule for the ONNX encoders: a compile the engine refused
//! is never cached or used.
//!
//! ONNX Runtime's Core ML provider asks for `CPUAndNeuralEngine`. When the
//! engine has no resources, Core ML builds the plan for another unit and
//! returns a working session without an error, and the session reports the
//! engine. The provider exposes nothing of this to ONNX Runtime; Core ML
//! records it in this process's unified log, subsystem `com.apple.coreml`:
//! `Hardware fall back after plan build failure.` (measured with the engine
//! held by another process: 4 such lines and 8 `Failed to create E5
//! free). Rust has no OSLog binding, so the log is read through
//! `/usr/bin/log show` for this process id over the seconds since the
//! compile started. A log that cannot be read counts as a refusal, and so
//! does a log switched off (`OS_ACTIVITY_MODE` set to `disable` or `off`: the
//! read then succeeds empty, which must not pass for clean) and a read that
//! does not finish within `LOG_READ_SECONDS`. The read proves the log is live:
//! before it, a canary with a fresh token goes to the unified log through
//! `syslog(3)` (which lands under this process's id), and the read must
//! return it with the Core ML lines; a missing canary is an unreadable log,
//! whatever switched logging off. The variable's value is only a fast path.
//!
//! `syslog(3)` and `/usr/bin/log` are unix; the declaration and the read are
//! compiled only there (a Windows link has no `syslog` symbol). On every other
//! platform there is no unified log to read: the canary goes to stderr, where
//! no reader looks, and the read returns an error at once, so `process_log`
//! is `Err` and `refusal_since` reports a refusal ("the process log could not
//! be read"), never a clean compile. Only a Core ML engine session is checked,
//! and Core ML is macOS-only, so no product path reaches that answer there.

mod coreml_fallback_marker;
mod log_read_seconds;
mod log_reader;
mod process_log;
mod refusal_in;
mod refusal_since;
mod remove_cached_graph;
#[cfg(unix)]
mod run_bounded;
#[cfg(any(test, feature = "test-seams"))]
mod with_log_reader;

pub use coreml_fallback_marker::COREML_FALLBACK_MARKER;
pub use log_read_seconds::LOG_READ_SECONDS;
pub use log_reader::LogReader;
pub use refusal_in::refusal_in;
pub use refusal_since::refusal_since;
pub use remove_cached_graph::remove_cached_graph;
#[cfg(any(test, feature = "test-seams"))]
pub use with_log_reader::with_log_reader;
#[cfg(all(unix, feature = "test-seams"))]
use process_log::{logging_switched_off, read_with_canary_within};

/// Test-only access to the live log read for the validation program
/// `engine_refusal_live` (ruling S-502); built only with `test-seams`.
#[cfg(all(unix, feature = "test-seams"))]
pub mod test_seams;

#[cfg(test)]
mod tests;
