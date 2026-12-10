use std::collections::BTreeMap;

use persistence_kit::*;
use substrate_lib::verbs::LatticeAnchor;
use substrate_types::RowState;

use super::{declared, fileable, reason, Counts, ACTOR, VERB};
use crate::drawer_fingerprint::{uuid_text, EstateFingerprintFamilies};
use crate::fact_source_regrade::{bits, estate_identity, fact_event, text};

/// The tables the repair reads, each with its provenance column (drawers name
/// it `provenance`, the others `provenanceBitmap`).
const TABLES: [(&str, &str); 3] = [("drawers", "provenance"), ("kg_facts", "provenanceBitmap"), ("tunnels", "provenanceBitmap")];

/// Maps every row of `storage`'s drawers, kg_facts and tunnels whose
/// `adjectiveBitmap` holds an undeclared value, or is secret and public
/// together ([`declared`]), in one transaction, and returns the run's
/// [`Counts`]: how many rows of each table it wrote, how many of those are not
/// [`fileable`], and the S-41 observation counts described below. One audit
/// event per written row: verb [`VERB`], actor
/// [`ACTOR`], the row's before and after bitmaps, and a reason that names the
/// table and the cause and no content ([`reason`]). A repaired drawer's
/// `content_fingerprint` is refreshed in the same update; a drawer row that does
/// not decode keeps its stored fingerprint and is still repaired, and the count
/// of such rows is printed on stderr. A written row that is not [`fileable`]
/// (its new bitmap fails a forbidden combination, or its state raw is
/// undeclared) is written anyway and counted
/// ([`Counts::forbidden_combinations`]; LOCUSKIT_SPEC § FACT_SOURCE_REGRADE,
/// Upgrade), and the count is
/// printed on stderr. S-41 also counts declared accepted drawers and facts whose
/// post-repair trust (adjective bits 18-23) is outside 3..=5, including rows left
/// unchanged, on every run; tunnels are not counted. These observations add no
/// writes, are excluded from [`Counts::total`], and add no upgrade step. Each
/// nonzero count is printed on stderr, with no id or content. The access event
/// is built directly: a stored row in any state,
/// including Cluster B/C, may hold such a value, while `mutate` is a self-loop
/// only on the four Cluster-A states (active, pending, contested and accepted).
/// Events are stamped from `now_ms` by the estate clock the drawer store
/// stamps from (`estate_stamp`); a retried transaction draws fresh stamps from
/// it.
pub fn backfill(storage: &dyn Storage, now_ms: i64) -> StorageResult<Counts> {
    // The LocusKit schema is registered as `backfill_accepted` does.
    storage.open(&crate::schema::schema())?;
    let mut counts = Counts::default();
    storage.transaction(IsolationLevel::Serializable, &mut |txn| {
        counts = Counts::default();
        let rows = txn.row_store();
        let audit = txn.audit_log();
        let (estate_uuid, raw) = estate_identity(rows.as_ref())?;
        // Built once: generating the families is the costly part of a
        // fingerprint.
        let families = EstateFingerprintFamilies::new(uuid_text(&estate_uuid));
        let mut undecodable = 0usize;
        for (table, provenance_column) in TABLES {
            let stored = rows.query(table, None,
                &[OrderClause::new(Column::new(table, "id"), OrderDirection::Ascending)], None, None)?;
            let mut written = 0usize;
            for row in stored {
                let prior = bits(row.get("adjectiveBitmap"));
                let after = declared(prior);
                // S-41 observes the post-repair bitmap before skipping an
                // unchanged row, so reruns report the same accepted rows.
                if crate::fact_source_regrade::declared_state(after) == Some(RowState::Accepted)
                    && !(3..=5).contains(&((after >> 18) & 63))
                {
                    match table {
                        "drawers" => counts.accepted_outside_floor_drawers += 1,
                        "kg_facts" => counts.accepted_outside_floor_facts += 1,
                        _ => {}
                    }
                }
                let id = text(row.get("id"));
                if after == prior {
                    continue;
                }
                let operational = bits(row.get("operationalBitmap"));
                let provenance = bits(row.get(provenance_column));
                if !fileable(after, operational, provenance) {
                    counts.forbidden_combinations += 1;
                }
                // Drawers carry their own lattice anchor; facts and tunnels
                // have none of their own, so theirs is empty.
                let anchor = LatticeAnchor::udc_qid(&text(row.get("udcCode")), &text(row.get("wikidataQID")));
                let mut values = BTreeMap::from([("adjectiveBitmap".to_string(), TypedValue::Bitmap(after))]);
                if table == "drawers" {
                    // The drawer fingerprint hashes the adjective bitmap, and
                    // readers take the stored column as the row's fingerprint,
                    // so it is refreshed in the same update, as every gated
                    // drawer write refreshes it.
                    // A row that does not decode (a stored value the decoder
                    // refuses, such as a non-UUID lineage) has no fingerprint a
                    // reader could trust anyway: its access is still tightened
                    // and its stored fingerprint left as it is, so one bad row
                    // never rolls back the repair of every other row.
                    let mut repaired = row.clone();
                    repaired.values.insert("adjectiveBitmap".to_string(), TypedValue::Bitmap(after));
                    if let Ok(drawer) = crate::drawer_store_inmemory::drawer_from_row(&repaired) {
                        let fingerprint = families.fingerprint(&drawer);
                        values.insert("content_fingerprint".to_string(), TypedValue::Blob(fingerprint.wire_bytes().to_vec()));
                    } else {
                        undecodable += 1;
                    }
                }
                rows.update(table, values, &StoragePredicate::Eq(Column::new(table, "id"), TypedValue::Text(id.clone())))?; // id-binding: stored-row key
                audit.append(fact_event(estate_uuid, &id, crate::estate_stamp::estate_stamp(&raw, now_ms)?, VERB, (prior, operational, provenance),
                    (after, operational, provenance), anchor, ACTOR,
                    reason(prior, table)))?;
                written += 1;
            }
            match table {
                "drawers" => counts.drawers = written,
                "kg_facts" => counts.kg_facts = written,
                _ => counts.tunnels = written,
            }
        }
        if undecodable > 0 {
            // A count only, on stderr (the crate has no log facade): the rows' ids
            // and content are not logged.
            eprintln!("[locus_kit] access-field repair: {undecodable} drawer row(s) did not decode; their stored fingerprint was kept");
        }
        if counts.forbidden_combinations > 0 {
            // A count only, on stderr: the rows' ids and content are not logged.
            eprintln!("[locus_kit] access-field repair: {} repaired row(s) now fail a forbidden combination or carry an undeclared state",
                counts.forbidden_combinations);
        }
        if counts.accepted_outside_floor_drawers > 0 {
            eprintln!("[locus_kit] access-field repair: {} accepted drawer(s) have trust outside 3...5",
                counts.accepted_outside_floor_drawers);
        }
        if counts.accepted_outside_floor_facts > 0 {
            eprintln!("[locus_kit] access-field repair: {} accepted fact(s) have trust outside 3...5",
                counts.accepted_outside_floor_facts);
        }
        Ok(())
    })?;
    Ok(counts)
}
