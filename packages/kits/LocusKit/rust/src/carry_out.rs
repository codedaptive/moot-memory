use crate::error::LocusKitError;

/// Keeps `error` in `slot` for the caller to return after the source
/// transaction, and gives the closure the storage error that rolls it back.
/// The paths using it run `source_transaction`, which stamps the observer
/// session with `source_mutation_now()`; `source_transaction_at`'s typed carry
/// would stamp it with the caller's clock instead.
pub(crate) fn carry_out(slot: &mut Option<LocusKitError>, error: LocusKitError) -> persistence_kit::StorageError {
    *slot = Some(error);
    persistence_kit::StorageError::TransactionConflict { detail: "carried-out refusal".to_string() }
}
