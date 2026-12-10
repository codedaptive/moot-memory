// drain_lease_trace.rs: `DrainLeaseTrace`, the drain worker's lease counts and the
// condition a test waits on (test builds only).

use super::*;

#[cfg(test)]
#[derive(Default)]
pub(super) struct DrainLeaseTrace {
    pub(super) snapshot: std::sync::Mutex<DrainLeaseTraceSnapshot>,
    pub(super) changed: std::sync::Condvar,
}
