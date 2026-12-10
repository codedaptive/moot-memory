use super::*;

/// `Storage` wrapper that applies [`device_local_bits`], the arrival rule, a
/// peer's source re-grade and S-3 against a peer's erase of an ever-accepted
/// drawer on every sync-tagged write and drawer tombstone (module doc), and
/// forwards everything else to `base` unchanged.
///
/// The audit events of a peer's source re-grade applied here and of an inbound
/// fact filed contested, and the HLC of a ledgered peer erase, are stamped by
/// the estate clock the drawer store stamps from (`estate_stamp`), so they
/// order with the store's own stamps across calls and wrappers.
pub struct InboundSyncStorage {
    pub(super) base: Arc<dyn Storage>,
}
