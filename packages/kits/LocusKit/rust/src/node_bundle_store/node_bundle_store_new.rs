use crate::error::LocusKitError;
use crate::schema;
use persistence_kit::storage::Storage;
use std::sync::Arc;

use super::NodeBundleStore;

impl NodeBundleStore {
    /// The room-key used for a wing-level roll-up row. Matches the
    /// `ContainerFingerprintStore::WING_ROLLUP_ROOM` convention so
    /// `rooms()` can exclude it consistently.
    pub const WING_ROLLUP_ROOM: &'static str = "";

    /// Open the store over a `Storage` handle. The open call is idempotent,
    /// so the storage can be shared with other LocusKit stores.
    pub fn new(storage: Arc<dyn Storage>) -> Result<Self, LocusKitError> {
        storage
            .open(&schema::schema())
            .map_err(LocusKitError::Storage)?;
        Ok(NodeBundleStore { storage })
    }
}
