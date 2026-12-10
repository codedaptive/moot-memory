use crate::adjectives::State;
use crate::error::LocusKitError;
use crate::estate::Estate;

impl Estate {
    // -----------------------------------------------------------------------
    // Private helpers
    // -----------------------------------------------------------------------

    /// Resolve the owner identifier from the manifest, falling back to
    /// "estate" when empty.
    pub(super) fn changed_by_or_estate(&self) -> String {
        let id = self
            .store
            .read_manifest()
            .map(|m| m.owner_identifier)
            .unwrap_or_default();
        if id.is_empty() {
            "estate".to_string()
        } else {
            id
        }
    }

    /// Current time as epoch **milliseconds**. Used anywhere a store method
    /// takes `now: i64`.
    ///
    /// Milliseconds is the unit the whole boundary consumes: `HLCGenerator::send`
    /// (`hlc.rs`) stores the value directly as `last_physical`, and
    /// `TypedValue::Timestamp` (`persistence_kit::sqlite`) serializes it with
    /// `from_timestamp_millis`. Nothing multiplies on the way in — the store
    /// passes the caller's value straight through.
    ///
    /// Passing seconds here backdates the event to 1970. That is not merely a
    /// wrong date: audit consumers order by packed HLC, so once a restart clears
    /// the in-memory generator, a seconds-valued mutation sorts *before* the
    /// capture it modified.
    pub(super) fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    // -----------------------------------------------------------------------
    // mutate
    // -----------------------------------------------------------------------

    /// Refuse adjective corrections before the no-op check or gate unless the
    /// drawer is active. Compare the six-bit state raw without decoding it so
    /// every non-active value, including an unassigned raw, is refused unchanged.
    pub(super) fn require_active_for_adjective_correction(adjective_bitmap: i64) -> Result<(), LocusKitError> {
        /// Shared refusal text for all three correction kinds; byte-identical
        /// to the Swift correction path's reason.
        const NOT_ACTIVE_REASON: &str = "adjective correction refused: the drawer is not active";

        let raw = adjective_bitmap & 63;
        if raw != State::Active.raw_value() {
            return Err(LocusKitError::DisciplineViolation {
                from: raw,
                to: raw,
                reason: NOT_ACTIVE_REASON.into(),
            });
        }
        Ok(())
    }
}
