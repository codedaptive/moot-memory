// wait_for_drain_lease.rs: the test-build `CorpusContentEngine` reads of the drain
// worker's lease trace, and the wait on it.

use super::*;

#[cfg(test)]
impl CorpusContentEngine {
    pub(super) fn drain_lease_trace(&self) -> Arc<DrainLeaseTrace> {
        Arc::clone(&self.queue_state().lock().expect("queue state").as_ref()
            .expect("mounted queue").lease_trace)
    }

    pub(super) fn drain_lease_snapshot(&self) -> DrainLeaseTraceSnapshot {
        *self.drain_lease_trace().snapshot.lock().expect("lease trace")
    }

    pub(super) fn wait_for_drain_lease(
        &self,
        predicate: impl Fn(&DrainLeaseTraceSnapshot) -> bool,
        timeout: Duration,
    ) -> DrainLeaseTraceSnapshot {
        let trace = self.drain_lease_trace();
        let deadline = std::time::Instant::now() + timeout;
        let mut snapshot = trace.snapshot.lock().expect("lease trace");
        while !predicate(&snapshot) {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            let (next, _) = trace.changed.wait_timeout(snapshot, remaining).expect("lease trace wait");
            snapshot = next;
        }
        *snapshot
    }
}
