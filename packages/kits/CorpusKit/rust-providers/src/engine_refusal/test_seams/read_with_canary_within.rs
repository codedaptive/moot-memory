//! Test seam for the private bounded log read with the canary.
use std::time::Instant;

/// Test-only: the private read with the canary, `/usr/bin/log` bounded by `window`.
pub fn read_with_canary_within(started: Instant, window: std::time::Duration) -> Result<Vec<String>, String> {
    super::super::read_with_canary_within(started, window)
}
