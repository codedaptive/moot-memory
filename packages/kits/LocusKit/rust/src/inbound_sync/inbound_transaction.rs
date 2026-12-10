use super::*;

pub(super) struct InboundTransaction<'a> {
    pub(super) base: &'a dyn StorageTransaction,
    /// The base's answer to `table_exists` for `erasure_ledger`, or its error,
    /// asked before this transaction opened.
    pub(super) ledger: StorageResult<bool>,
}
