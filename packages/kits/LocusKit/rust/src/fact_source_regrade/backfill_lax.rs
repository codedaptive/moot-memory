use super::*;

/// The `mootx01 upgrade` step that re-grades lax facts once, raising and never
/// loosening their access, on an estate written before the filed-access floor
/// (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade).
/// In one transaction it re-grades active, pending and contested facts with a
/// held source, and marks stored whole floors on those whose source is empty or
/// absent. It returns how many facts it wrote, how many of those had their floor
/// read against the source today, and how many had a floor field cleared by the
/// source's audit trail, with those fields summed ([`LaxRepair`]). For a held
/// source, each field becomes the stricter of the fact's own, its filed-access
/// floor and its source's ([`stricter`]), so nothing loosens; the floor is recorded
/// on each written fact.
/// - **The floor is read against the source at filing time (LOCUSKIT_SPEC §
///   FACT_SOURCE_REGRADE, Upgrade).** A
///   source relaxed after filing would make a fact read as filed stricter than
///   the source today, so the floor is read at the filing instant. The source's
///   access is taken from its audit trail as it stood at the fact's `filedAt`
///   ([`source_access_at`]), and from the source row today when the trail does
///   not give the source's access at filing (it returned `None`) or `filedAt`
///   does not read ([`LaxRepair::fell_back`]; the event reason carries
///   [`FLOOR_READ_TODAY_NOTE`]).
/// - **A field the trail clears is noted (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE,
///   Upgrade).** When the floor read
///   at filing leaves unfloored a field the reading against the source today
///   would have floored, the event reason carries [`trail_cleared_note`] naming
///   those fields, and the fact is counted ([`LaxRepair::trail_cleared`],
///   [`LaxRepair::trail_cleared_fields`]).
/// - **An unrecorded floor (an estate written before the floor existed).** No
///   write has moved such a fact's access since filing, so its floor is the
///   fields it holds stricter than its source at filing time
///   ([`stricter_fields`]; LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Floor), and a
///   fact laxer than its source today
///   is tightened to it. When that floor differs from the one the fact reads
///   against its source today, it is recorded in this write, so no later
///   re-grade reads it against a later source.
/// - **A recorded floor, written before the per-field mark (LOCUSKIT_SPEC §
///   FACT_SOURCE_REGRADE, Upgrade).** It is
///   the access the fact held at its first re-grade, which no earlier write had
///   moved, so it is re-derived per field as the fields it holds stricter than
///   the source at filing time ([`re_derived_floor`]), and a fact whose recorded
///   floor alone changes is written too, with [`floor_recorded_reason`]. Every
///   floor it writes carries bit 36 (per field), so it is re-derived once and
///   never again; a floor already carrying bit 36 is never re-derived. A fact
///   whose audit history holds a [`DEMOTION_VERB`] event keeps its floor whole,
///   or, demoted with none recorded, takes its whole access: it is the access it
///   held while accepted (LOCUSKIT_SPEC § FACT_SOURCE_REGRADE, Upgrade). A
///   floor that falls back to the source
///   today cannot tell a field filed under a stricter source from one that
///   arrived stricter, so a fact held above a source relaxed since stays held
///   there.
/// - **An empty or absent source (upgrade only).** A recorded floor with bit 17
///   set and bit 36 clear keeps its entire stored payload, even undeclared floor
///   raws: only bit 36 is set. No floor is derived or normalized, no adjective or
///   other column changes, and no fallback or trail-cleared count applies. With
///   no recorded floor, or with bit 36 already set, the fact is left unwritten.
///   Live re-grades keep their existing recording and derivation rules.
///
/// One gate-admitted [`VERB`] event per written fact, actor [`UPGRADE_ACTOR`].
/// Accepted facts are [`backfill_accepted`]'s; retired facts are not re-graded.
/// Written facts with a held source are at the stricter of their floor and
/// source afterwards; source-less writes preserve access and the stored floor.
/// Every written fact carries bit 36, so a second run writes nothing. Events are
/// stamped from `now_ms` by the estate clock the drawer store stamps from
/// (`estate_stamp`); a retried transaction draws fresh stamps from it.
pub fn backfill_lax(storage: &dyn Storage, now_ms: i64) -> StorageResult<LaxRepair> {
    // The LocusKit schema is registered as [`backfill_accepted`] does.
    storage.open(&crate::schema::schema())?;
    let mut outcome = LaxRepair::default();
    storage.transaction(IsolationLevel::Serializable, &mut |txn| {
        outcome = LaxRepair::default();
        let rows = txn.row_store();
        let audit = txn.audit_log();
        let (estate_uuid, raw) = estate_identity(rows.as_ref())?;
        // Each source's trail is read once per run: a source has many facts.
        let mut trails: BTreeMap<String, Vec<audit_log::AuditEvent>> = BTreeMap::new();
        let facts = rows.query("kg_facts", None,
            &[OrderClause::new(Column::new("kg_facts", "id"), OrderDirection::Ascending)], None, None)?;
        for fact in facts.into_iter().filter(|row| covers(bits(row.get("adjectiveBitmap")))) {
            let source_id = crate::id_binding::storage_id_text(fact.get("sourceDrawerID")).unwrap_or_default();
            let source = if source_id.is_empty() { None } else { source_row(&source_id, rows.as_ref())? };
            let Some(source) = source else {
                if mark_whole_floor_without_source(&fact, &source_id, rows.as_ref(), audit.as_ref(),
                    estate_uuid, &mut || crate::estate_stamp::estate_stamp(&raw, now_ms))? {
                    outcome.regraded += 1;
                }
                continue;
            };
            let source_key = crate::id_binding::id_key(&source_id);
            if !trails.contains_key(&source_key) {
                let trail = audit.events_for_row(row_key_derivation::deterministic_row_key(&source_id))?;
                trails.insert(source_key.clone(), trail);
            }
            let derived = re_derived_floor(&fact, &source, &trails[&source_key], audit.as_ref())?;
            // No demotion reason applies: the repair sees no accepted fact.
            let note = if derived.fell_back {
                FLOOR_READ_TODAY_NOTE.to_string()
            } else if !derived.cleared.is_empty() {
                trail_cleared_note(&derived.cleared)
            } else {
                String::new()
            };
            if write(&fact, &source, &source_id, None, false, derived.floor, &note, stricter, "", rows.as_ref(), audit.as_ref(),
                estate_uuid, UPGRADE_ACTOR, &mut || crate::estate_stamp::estate_stamp(&raw, now_ms))?.0 == FactWrite::Regraded {
                outcome.regraded += 1;
                if derived.fell_back { outcome.fell_back += 1; }
                if !derived.cleared.is_empty() {
                    outcome.trail_cleared += 1;
                    outcome.trail_cleared_fields += derived.cleared.len();
                }
            }
        }
        Ok(())
    })?;
    Ok(outcome)
}
