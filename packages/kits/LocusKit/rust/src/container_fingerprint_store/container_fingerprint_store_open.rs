use super::*;

impl ContainerFingerprintStore {
    /// The room-key used for a wing-level roll-up row, matching the
    /// node_bundles convention.
    pub const WING_ROLLUP_ROOM: &'static str = "";

    /// Open the store over a `Storage` handle. The handle is expected to be
    /// already opened by the caller (typically the Estate that owns it). This
    /// constructor calls `open` against the LocusKit schema.
    pub fn new(storage: Arc<dyn Storage>) -> Result<Self, LocusKitError> {
        storage
            .open(&schema::schema())
            .map_err(LocusKitError::Storage)?;
        Ok(ContainerFingerprintStore { storage })
    }
}
