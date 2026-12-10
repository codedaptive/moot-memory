// drain_lease_trace_snapshot.rs: `DrainLeaseTraceSnapshot`, the drain worker's
// lease counts a test reads (test builds only).

// Per-queue test observations synchronize lease handoffs without exposing a
// runtime seam.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct DrainLeaseTraceSnapshot {
    pub(super) standby_polls: u64,
    pub(super) holding_entries: u64,
    pub(super) reclaim_runs: u64,
    pub(super) reclaimed_jobs: u64,
}
