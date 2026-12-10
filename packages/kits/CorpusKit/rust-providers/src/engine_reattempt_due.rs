//! When an ONNX graph set re-attempts the Neural Engine from a fallback.

use std::time::Duration;

use crate::onnx_graph_set::REATTEMPT_SECONDS;

/// Whether an engine re-attempt is due: the set asked for the engine
/// (`requested_engine`), is not on it (`on_engine`), its re-attempts have not
/// ended (a re-attempt load overran), and the last re-attempt is
/// `REATTEMPT_SECONDS` old or more (`elapsed`), or there was none.
pub(crate) fn reattempt_due(requested_engine: bool, on_engine: bool, attempts_ended: bool,
                            elapsed: Option<Duration>) -> bool {
    requested_engine && !on_engine && !attempts_ended
        && !elapsed.is_some_and(|elapsed| elapsed.as_secs() < REATTEMPT_SECONDS)
}

#[cfg(test)]
#[path = "engine_reattempt_due_tests.rs"]
mod tests;
