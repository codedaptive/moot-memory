use super::*;

impl InboundRows {
    /// Inbound tombstone (a peer's hard delete). A tombstone carries no row
    /// content, so the write guard does not apply; on `drawers` two rules do,
    /// inside the one transaction that deletes (a direct call opens it on the
    /// owning storage; inside a block the block's transaction is used), after the
    /// ledger's presence is known (asked of the owner before its transaction
    /// opens, or carried into the block; a probe error refuses the delete with
    /// nothing deleted, module doc):
    /// - S-3 (LOCUSKIT_SPEC § S-3): every row the predicate matches is read and the
    ///   delete is refused when any live one was ever accepted
    ///   ([`refuse_erase_of_ever_accepted`]).
    /// - R-7 (ruling R-7): every matched row already gone here ([`gone_here`])
    ///   has its stored id recorded in `erasure_ledger`
    ///   ([`Self::tombstone_ledger_entries`], then
    ///   [`crate::record_erasure::record_erasure`]) before the delete: a
    ///   ledger entry that outlives a failed delete keeps an erased drawer erased,
    ///   while a delete that outlived its entry would be a resurrection, even under
    ///   a caller that went on after an error. A drawer tombstoned by a peer erase
    ///   that carries no ledger entry has its row as the only mark that it was
    ///   erased; without this the delete would remove that mark and a pre-erase
    ///   copy would land. A live row the delete removes is not ledgered: a delete
    ///   is not an erase. Every step runs before the delete, so an unledgerable
    ///   stored id (`StorageError::TypeMismatch`, [`ledger_id`]) or an estate with
    ///   no readable `estate_uuid` ([`ERASE_LEDGER_NO_ESTATE_REFUSAL`]) refuses the
    ///   delete with nothing written.
    ///
    /// Every other table forwards unchanged.
    pub(super) fn guarded_delete_sync(&self, t: &str, p: &StoragePredicate) -> StorageResult<usize> {
        if t != "drawers" { return self.base.delete_sync(t, p); }
        let apply = |rows: &dyn RowStore, audit: &dyn AuditLog, ledger_present: bool| -> StorageResult<usize> {
            refuse_erase_of_ever_accepted(p, rows, audit)?;
            for (id, stamp) in &self.tombstone_ledger_entries(p, rows, ledger_present)? {
                crate::record_erasure::record_erasure(rows, id, *stamp)?;
            }
            rows.delete_sync(t, p)
        };
        match &self.scope {
            InboundScope::Direct(owner) => {
                let ledger_present = owner.table_exists(ERASURE_LEDGER)?;
                let mut deleted = 0;
                owner.transaction(IsolationLevel::Serializable, &mut |txn| {
                    deleted = apply(txn.row_store().as_ref(), txn.audit_log().as_ref(), ledger_present)?;
                    Ok(())
                })?;
                Ok(deleted)
            }
            InboundScope::Transaction(ledger) => apply(self.base.as_ref(), self.audit.as_ref(), ledger.clone()?),
        }
    }

    /// The ledger entries a peer's `delete_sync` on `drawers` owes before it
    /// deletes (ruling R-7): one per row `predicate` matches on `rows` that is
    /// already gone here ([`gone_here`]), keyed on its stored id ([`ledger_id`]:
    /// text as stored, a `Uuid` as its uppercase text, any other type refused with
    /// `StorageError::TypeMismatch`) and stamped as [`Self::peer_erase_entry`]
    /// stamps a peer's erase marker (the same `ledger_present` rule, the same seam
    /// clock, the same [`ERASE_LEDGER_NO_ESTATE_REFUSAL`]). Every match is read (no
    /// limit): the engine's predicate names the id in more than one spelling, so
    /// one key can match a row per letter case, and each is ledgered as stored.
    /// Live rows yield nothing, and neither does a gone row whose id the ledger
    /// already holds in any spelling, so a delete of either reads no estate.
    fn tombstone_ledger_entries(&self, predicate: &StoragePredicate, rows: &dyn RowStore, ledger_present: bool)
        -> StorageResult<Vec<(String, substrate_types::hlc::HLC)>> {
        let mut gone = Vec::new();
        for row in rows.query("drawers", Some(predicate), &[], None, None)? {
            if !gone_here(&row.values) { continue; }
            let id = ledger_id(&row.values)?;
            if !gone.contains(&id) { gone.push(id); }
        }
        let mut entries = Vec::new();
        for id in gone {
            if let Some(entry) = self.peer_erase_entry(Some(&id), rows, ledger_present)? { entries.push(entry); }
        }
        Ok(entries)
    }
}
