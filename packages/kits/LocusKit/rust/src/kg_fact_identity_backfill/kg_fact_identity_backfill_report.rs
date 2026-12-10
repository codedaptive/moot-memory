/// Per-class row counts from one backfill run, kept as the audit trail.
/// Every scanned row lands in exactly one bucket; `inheritance_applied` is a
/// subset annotation on `local_drawer_ids`, not a bucket.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KGFactIdentityBackfillReport {
    /// Rows whose `sourceDrawerID` was non-empty (the scan set).
    pub scanned: usize,
    /// Class A: resolves against this estate's `drawers.id` — left as is.
    pub local_drawer_ids: usize,
    /// Class-A rows whose all-zero pre-identity-column bitmaps were backfilled
    /// with the source drawer's bitmaps (inheritance, applied retroactively).
    pub inheritance_applied: usize,
    /// Class D: a known MCP host identity, moved to `addedBy`.
    pub host_identities: usize,
    /// Class B: a foreign palace stable source key, moved to
    /// `foreignSourceKey`.
    pub foreign_palace_keys: usize,
    /// Class C: an imported triple's own id, moved to `foreignRecordID`.
    pub triple_ids: usize,
    /// Zero rules matched, more than one matched, or the target column
    /// was unexpectedly occupied — left in place, counted.
    pub unclassified: usize,
}
