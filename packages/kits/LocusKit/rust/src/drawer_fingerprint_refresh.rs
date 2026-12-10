//! The `mootx01 upgrade` pass that rewrites every stale drawer
//! `content_fingerprint` once (LOCUSKIT_SPEC
//! § FACT_SOURCE_REGRADE, Upgrade).
//!
//! Why a refresh: the fingerprint hashes the estate UUID and the drawer's
//! lineage as text, and both ports hash Swift's uppercase `uuidString` form
//! ([`crate::drawer_fingerprint::uuid_text`]). A drawer the Rust port stored
//! before it hashed that form carries a fingerprint hashed from the lowercase
//! form, which matches no recompute; so does a drawer whose unset lineage was
//! hashed from a random UUID before the decode became deterministic
//! (LOCUSKIT_SPEC, Unset lineage on decode). A Rust-written row is not told
//! apart from a Swift-written one: the pass recomputes every drawer and writes
//! only a fingerprint that differs, so a Swift-written row and a row already
//! refreshed write nothing, and a second run writes nothing. The fingerprint is
//! derived, not an access field, so no audit event is written. SQLite only;
//! PostgreSQL is forward-only.

use std::collections::BTreeMap;

use persistence_kit::*;

use crate::drawer_fingerprint::{uuid_text, EstateFingerprintFamilies};
use crate::fact_source_regrade::{estate_identity, text};

/// Rewrites, in one transaction, the stored `content_fingerprint` of every
/// drawer row whose row decodes and whose stored fingerprint is not the one it
/// hashes to under the estate's families, and returns how many it rewrote. A
/// row that does not decode keeps its stored fingerprint. The count of such
/// rows is printed on stderr, with no id or content.
pub fn backfill(storage: &dyn Storage) -> StorageResult<usize> {
    // The LocusKit schema is registered as the access-field repair does.
    storage.open(&crate::schema::schema())?;
    let mut rewritten = 0usize;
    storage.transaction(IsolationLevel::Serializable, &mut |txn| {
        rewritten = 0;
        let rows = txn.row_store();
        let (estate_uuid, _) = estate_identity(rows.as_ref())?;
        // Built once: generating the families is the costly part of a
        // fingerprint.
        let families = EstateFingerprintFamilies::new(uuid_text(&estate_uuid));
        let mut undecodable = 0usize;
        let stored = rows.query("drawers", None,
            &[OrderClause::new(Column::new("drawers", "id"), OrderDirection::Ascending)], None, None)?;
        for row in stored {
            let Some(fingerprint) = refreshed_fingerprint(&row, &families) else {
                continue;
            };
            let Ok(fingerprint) = fingerprint else {
                undecodable += 1;
                continue;
            };
            rows.update("drawers", BTreeMap::from([("content_fingerprint".to_string(), TypedValue::Blob(fingerprint))]),
                &StoragePredicate::Eq(Column::new("drawers", "id"), TypedValue::Text(text(row.get("id")))))?; // id-binding: stored-row key
            rewritten += 1;
        }
        if undecodable > 0 {
            // A count only, on stderr (the crate has no log facade): the row
            // ids and content are not logged.
            eprintln!("[locus_kit] fingerprint refresh: {undecodable} drawer row(s) did not decode; their stored fingerprint was kept");
        }
        Ok(())
    })?;
    Ok(rewritten)
}

/// The fingerprint to store for one drawer row: `None` when the stored
/// `content_fingerprint` already is the one the row hashes to, `Some(Err(()))`
/// when the row does not decode, and `Some(Ok(bytes))` otherwise.
fn refreshed_fingerprint(row: &StorageRow, families: &EstateFingerprintFamilies) -> Option<Result<Vec<u8>, ()>> {
    let Ok(drawer) = crate::drawer_store_inmemory::drawer_from_row(row) else {
        return Some(Err(()));
    };
    let fingerprint = families.fingerprint(&drawer).wire_bytes().to_vec();
    match row.get("content_fingerprint") {
        Some(TypedValue::Blob(stored)) if *stored == fingerprint => None,
        _ => Some(Ok(fingerprint)),
    }
}
