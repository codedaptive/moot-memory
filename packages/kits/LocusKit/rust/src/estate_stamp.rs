//! One stamp from an estate's shared clock ([`crate::estate_clock`]), for the
//! inbound seam and the upgrade backfills, which write through `Storage` and so
//! refuse with a `StorageError`.

use persistence_kit::{StorageError, StorageResult};
use substrate_types::hlc::HLC;

use crate::clock_refusal::clock_refusal;

/// Draws the next send stamp at wall time `now_ms` from the clock of the
/// estate whose raw `estate_uuid` text is `estate_text`. An exhausted clock
/// refuses with [`clock_refusal`]'s `ConstraintViolation` and is left as it
/// was. A poisoned clock lock refuses with `BackendUnavailable`, the storage
/// counterpart of the store's `DatabaseUnavailable` for the same case.
pub(crate) fn estate_stamp(estate_text: &str, now_ms: i64) -> StorageResult<HLC> {
    crate::estate_clock::shared(estate_text)
        .lock()
        .map_err(|e| StorageError::BackendUnavailable { reason: e.to_string() })?
        .send(now_ms)
        .map_err(clock_refusal)
}

#[cfg(test)]
#[path = "estate_stamp_tests.rs"]
mod tests;
