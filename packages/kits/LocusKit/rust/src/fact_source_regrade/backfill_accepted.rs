//! The upgrade step that demotes accepted facts laxer than their source ([`backfill_accepted`]).

use persistence_kit::{Column, IsolationLevel, OrderClause, OrderDirection, Storage, StorageResult};

use super::{bits, demotion_reason, estate_identity, is_accepted, regraded, source_row, write, FactWrite, UPGRADE_ACTOR};

/// The `mootx01 upgrade` step that applies the accepted-facts re-grade once to
/// an estate written before it (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade). An accepted fact
/// whose source is stricter on some access field can keep laxer access than that
/// source, and no later write reaches it until the source tightens again. This
/// demotes every accepted fact whose source is stricter on some access field,
/// giving it the stricter of its own access and the source's on each field
/// ([`stricter`](super::stricter)), with the same two events a live re-grade writes, in one
/// transaction, and returns how many it demoted. A fact its source is nowhere
/// stricter than stays accepted and is not written; no field widens. Each demoted
/// fact's floor is recorded as the stricter of its floor and the access it held
/// while accepted, on every field (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Floor,
/// Demoted).
/// Active, pending and contested facts are [`backfill_lax`](super::backfill_lax)'s; retired facts are
/// not re-graded. Every demoted fact is contested afterwards, so a second run
/// demotes nothing. Events are stamped from `now_ms` by the estate clock the
/// drawer store stamps from (`estate_stamp`); a retried transaction draws fresh
/// stamps from it.
pub fn backfill_accepted(storage: &dyn Storage, now_ms: i64) -> StorageResult<usize> {
    // Register the LocusKit schema (the upgrade's schema step already applied
    // its ladder, so this is a no-op migration) before the tables are read.
    storage.open(&crate::schema::schema())?;
    let mut demoted_count = 0usize;
    storage.transaction(IsolationLevel::Serializable, &mut |txn| {
        demoted_count = 0;
        let rows = txn.row_store();
        let audit = txn.audit_log();
        let (estate_uuid, raw) = estate_identity(rows.as_ref())?;
        let facts = rows.query("kg_facts", None,
            &[OrderClause::new(Column::new("kg_facts", "id"), OrderDirection::Ascending)], None, None)?;
        for fact in facts.into_iter().filter(|row| is_accepted(bits(row.get("adjectiveBitmap")))) {
            let source_id = crate::id_binding::storage_id_text(fact.get("sourceDrawerID")).unwrap_or_default();
            if source_id.is_empty() { continue; }
            let Some(source) = source_row(&source_id, rows.as_ref())? else { continue };
            let reason = demotion_reason(&source_id, None, 0);
            if write(&fact, &source, &source_id, None, false, None, "", regraded, &reason, rows.as_ref(), audit.as_ref(),
                estate_uuid, UPGRADE_ACTOR, &mut || crate::estate_stamp::estate_stamp(&raw, now_ms))?.0 == FactWrite::Demoted {
                demoted_count += 1;
            }
        }
        Ok(())
    })?;
    Ok(demoted_count)
}
