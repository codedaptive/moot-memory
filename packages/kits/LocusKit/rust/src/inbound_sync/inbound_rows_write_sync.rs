use super::*;

impl InboundRows {
    /// One sync-tagged write: the device-local bits and the arrival rule applied,
    /// then `write`, then the re-grade it carries and any arrival demotion
    /// ([`Self::follow`]), all in one transaction when it carries a re-grade or a
    /// demotion, or the row is a drawer. Every drawers row takes the transaction,
    /// with the ledger's presence known before it opens (asked of the owner's
    /// `table_exists`, or carried into the block; a probe error refuses the row
    /// with nothing written, module doc): inside it, before the write, a write to a drawer this device erased is
    /// refused ([`refuse_write_to_erased`], ruling R-7), and then a row with an
    /// erase marker ([`expunged_drawer`]), a peer's erase, is checked against S-3
    /// ([`refuse_erase_of_ever_accepted`], LOCUSKIT_SPEC § S-3). An erase that passes
    /// both has its ledger entry prepared ([`Self::peer_erase_entry`]) and its id,
    /// as sent, recorded in `erasure_ledger`
    /// ([`crate::record_erasure::record_erasure`]) before the row is
    /// written, in the same transaction, so the drawer stays erased here after a
    /// later tombstone removes its row. An erase marker for a drawer with no local
    /// row is applied and ledgered the same way (the erase wins). An erase whose id
    /// cannot be ledgered ([`ledger_id`], `StorageError::TypeMismatch` on `id`) or
    /// that arrives on an estate with no readable `estate_uuid`
    /// ([`ERASE_LEDGER_NO_ESTATE_REFUSAL`]) is refused with nothing written. A row
    /// of any other table with no re-grade and no demotion is written directly.
    pub(super) fn write_sync(&self, t: &str, v: BTreeMap<String, TypedValue>,
        write: &dyn Fn(&dyn RowStore, BTreeMap<String, TypedValue>) -> StorageResult<RowHandle>) -> StorageResult<RowHandle> {
        let plan = self.regrade_plan(t, &v)?;
        let erased = expunged_drawer(t, &v);
        // The id an applied erase is ledgered under, taken as sent, before
        // any rewrite of the row.
        let ledger_id = match &erased { Some(_) => Some(ledger_id(&v)?), None => None };
        let drawer_ids = drawer_id_spellings(t, &v);
        let v = device_local_bits(t, v, self.base.as_ref())?;
        let (v, demotion) = fact_source_regrade::normalized_arrival(t, v, self.base.as_ref())?;
        // `erased` is only ever set on a drawers row, so the table test covers it.
        if t != "drawers" && plan.is_none() && demotion.is_none() { return write(self.base.as_ref(), v); }
        // Only a drawers row reads the ledger (R-7, and an erase marker's
        // entry); its presence is known before the transaction opens.
        let drawer = t == "drawers";
        let apply = |rows: &dyn RowStore, audit: &dyn AuditLog, ledger_present: bool, v: BTreeMap<String, TypedValue>|
            -> StorageResult<RowHandle> {
            if let Some(ids) = &drawer_ids {
                refuse_write_to_erased(ids, rows, ledger_present)?;
            }
            if let Some(erased) = &erased {
                refuse_erase_of_ever_accepted(erased, rows, audit)?;
            }
            if let Some((id, stamp)) = self.peer_erase_entry(ledger_id.as_deref(), rows, ledger_present)? {
                crate::record_erasure::record_erasure(rows, &id, stamp)?;
            }
            let handle = write(rows, v)?;
            self.follow(plan.as_ref(), demotion.as_ref(), rows, audit)?;
            Ok(handle)
        };
        match &self.scope {
            InboundScope::Direct(owner) => {
                let ledger_present = drawer && owner.table_exists(ERASURE_LEDGER)?;
                let mut handle = None;
                owner.transaction(IsolationLevel::Serializable, &mut |txn| {
                    handle = Some(apply(txn.row_store().as_ref(), txn.audit_log().as_ref(), ledger_present, v.clone())?);
                    Ok(())
                })?;
                handle.ok_or_else(|| StorageError::TransactionEnded { detail: "inbound sync write wrote no row".into() })
            }
            InboundScope::Transaction(ledger) => {
                let ledger_present = drawer && ledger.clone()?;
                apply(self.base.as_ref(), self.audit.as_ref(), ledger_present, v)
            }
        }
    }

    /// Prepare the ledger entry for a peer's erase this seam is about to apply
    /// (ruling R-7): `id` as sent and an `erased_hlc` stamp, for
    /// [`crate::record_erasure::record_erasure`] to record on `rows`, the
    /// store of the transaction the erase is written in, before the write, so the
    /// erase and its ledger entry commit together. Without the entry a later peer
    /// `delete_sync` would remove the tombstoned row, the only other mark that the
    /// drawer was erased, and a third peer's pre-erase copy would land.
    /// [`Self::guarded_delete_sync`] prepares the same entry, through this
    /// function, for a gone row it deletes. `None` for a row that is not an erase
    /// (`id` is `None`).
    ///
    /// Every step that can fail other than the ledger insert itself runs here,
    /// before anything is written, so a failure refuses the erase with nothing
    /// written even under a caller that went on after an error.
    /// The ledger is probed first, under every spelling of `id`
    /// ([`crate::id_binding::text_id_spellings`]): an id it already holds in any
    /// of those spellings needs no entry (`Ok(None)`), so no second spelling is recorded
    /// and no estate is read for it. A base whose schema declares no
    /// `erasure_ledger` (`ledger_present` false, the base's `table_exists` answer
    /// asked before the transaction, module doc) records nothing (`Ok(None)`) and
    /// the ledger is not read; with the table present any query error propagates,
    /// whatever its text, and the erase is refused with it. The estate is read
    /// only for an id that must be recorded.
    ///
    /// `erased_hlc` is stamped by the estate clock over the estate's uuid text
    /// (`estate_stamp`), the one the re-grade and the drawer store stamp with,
    /// at wall-clock time: the envelope HLC the engine applied the row under
    /// never reaches the seam. An estate with no readable `estate_uuid` keys no
    /// clock, so its peer erase is refused with [`ERASE_LEDGER_NO_ESTATE_REFUSAL`]
    /// rather than applied unledgered. A clock that cannot draw the stamp refuses
    /// the erase with [`CLOCK_EXHAUSTED_REFUSAL`] ([`clock_refusal`]).
    pub(super) fn peer_erase_entry(&self, id: Option<&str>, rows: &dyn RowStore, ledger_present: bool)
        -> StorageResult<Option<(String, substrate_types::hlc::HLC)>> {
        let Some(id) = id else { return Ok(None) };
        if !ledger_present { return Ok(None); }
        let probe = crate::id_binding::text_id_eq(Column::new(ERASURE_LEDGER, "drawer_id"), id);
        if !rows.query(ERASURE_LEDGER, Some(&probe), &[], Some(1), None)?.is_empty() { return Ok(None); }
        let raw = match fact_source_regrade::estate_identity(rows) {
            Ok((_, raw)) => raw,
            // The re-grade's own refusal names the re-grade; this one names
            // the erase it refuses. Storage errors pass through unchanged.
            Err(StorageError::ConstraintViolation { .. }) =>
                return Err(StorageError::ConstraintViolation { detail: ERASE_LEDGER_NO_ESTATE_REFUSAL.to_string() }),
            Err(error) => return Err(error),
        };
        Ok(Some((id.to_string(), crate::estate_stamp::estate_stamp(&raw, now_ms())?)))
    }
}
