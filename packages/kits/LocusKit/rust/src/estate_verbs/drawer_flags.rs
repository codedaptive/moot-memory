use crate::error::LocusKitError;
use crate::estate::Estate;

impl Estate {
    /// Set or clear bit 26 (`IS_ANOMALOUS`) on one drawer's
    /// `operational_bitmap`. Estate-level pass-through over
    /// `DrawerStore::set_anomalous_flag` — the write seam for
    /// GeniusLocusKit's room-cohesion anomaly sweep (`anomaly_flag_sweep`).
    ///
    /// A DERIVED SIGNAL write: no audit event, no supersession cascade,
    /// no lifecycle or lineage field touched. `now` is accepted for
    /// call-site determinism but is not used by the write itself (bit 26
    /// carries no timestamp). Returns 0 when the drawer is not found or
    /// the bit is already in the requested state; 1 on success.
    pub fn set_anomalous_flag(
        &self,
        drawer_id: &str,
        anomalous: bool,
        _now: i64,
    ) -> Result<usize, LocusKitError> {
        // `_now` is accepted for call-site determinism discipline but is not
        // used by the write itself: the anomalous bit carries no timestamp.
        self.store.set_anomalous_flag(drawer_id, anomalous)
    }

    // ── Content-derived columns and the span index bit ──

    /// Write (or clear) one drawer's SSC facts. Estate-level pass-through
    /// over `DrawerStore::set_ssc_facts` — the seam the enrichment stage writes
    /// through after the drawer write.
    pub fn set_ssc_facts(&self, drawer_id: &str, facts: Option<&str>) -> Result<usize, LocusKitError> {
        self.store.set_ssc_facts(drawer_id, facts)
    }

    /// Set bit 27 (`SPAN_INDEXED`) on one drawer after the span-encode duty
    /// wrote its span rows. Pass-through over `DrawerStore::set_span_indexed`.
    pub fn set_span_indexed(&self, drawer_id: &str) -> Result<usize, LocusKitError> {
        self.store.set_span_indexed(drawer_id)
    }
}
