// backfill_provider_coverage.rs: the public coverage backfill, which registers
// the desired claims itself and runs `backfill_coverage`.

use super::*;

impl CorpusContentEngine {
    /// Backfill MISSING provider representations (trainable AND stateless
    /// slots alike — an upgrade can add either), driven by the coverage
    /// table — writes ONLY what is absent under each slot's CURRENT basis
    /// digest. Never touches BM25, never folds counts, never rewrites
    /// covered providers' rows. Per batch: vector rows first, coverage
    /// rows second — a crash leaves coverage LAGGING the durable vectors,
    /// never ahead. Registers the desired claims first (`register_desired_claims`)
    /// and writes a slot's float row only while that set holds its lane-1
    /// key, so a released lane-1 claim on a covered model stays released.
    pub fn backfill_provider_coverage(
        &self,
        now_millis: i64,
        batch_size: usize,
    ) -> CorpusKitResult<usize> {
        self.backfill_coverage(now_millis, batch_size, None)
    }
}
