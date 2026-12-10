use super::*;

pub(super) struct InboundRows {
    pub(super) base: Arc<dyn RowStore>,
    /// The audit log a re-grade applied here appends to.
    pub(super) audit: Arc<dyn AuditLog>,
    /// Where these rows' calls run: directly on the storage, or inside a
    /// caller's transaction block.
    pub(super) scope: InboundScope,
}
