use super::*;

impl InboundSyncStorage {
    /// Wrap `base`, the estate storage a sync engine applies into.
    pub fn new(base: Arc<dyn Storage>) -> Self {
        Self { base }
    }
}
