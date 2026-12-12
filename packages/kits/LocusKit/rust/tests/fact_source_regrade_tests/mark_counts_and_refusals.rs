//! The upgrade's mark: its count, its rollback on a refusal, and no mark from a live correction.
//!
//! A covered fact (active, pending or contested) whose `sourceDrawerID` is empty,
//! or names no drawer, has no source to derive its floor from. Such a fact can
//! hold a whole floor: bit 17 set, bit 36 clear. `backfill_lax` marks that stored
//! floor per field by setting bit 36 and nothing else. No field is derived,
//! relaxed or normalized, no source is invented, and the event is admitted through
//! the write gate on `Mutate` under the registered name, as every re-grade is.

use locus_kit::adjectives::AdjectiveSensitivity;
use locus_kit::fact_source_regrade::recording_floor;
use locus_kit::frames::MutationKind;
use locus_kit::kg_fact::KGFact;
use persistence_kit::*;

use super::support::{
    FILED_ACCESS, FORBIDDEN_FLOOR_ACCESS, HELD_FLOOR, MARK_ACTIVE, MARK_PENDING_MISSING,
    MISSING_DRAWER, MUTATE_NOW, NO_SOURCE, PENDING_RAW, PER_FIELD_MARK, audit_len, bits, events, fixture,
    mark_reason, plant_fact, record, regrade_events, row, whole_floor, with,
};

/// Secret sensitivity with public exportability in an adjective: I-22 refuses it
/// on every write path, so the mark's gate refuses it too.
const INVALID_ADJECTIVE: i64 = (48 << 6) | (32 << 12);

/// A fact the mark refuses. It sorts after `MARK_ACTIVE`, which is written first.
const REFUSED_MARK: &str = "00000000-0000-4000-8000-00000000f1f2";

/// Two marks and a held re-derivation in one run: the count covers all three, and
/// each mark carries its own reason while the held floor is derived as on its own.
#[test]
fn the_upgrade_counts_its_marks_and_a_held_source_re_derivation_together_in_one_run() {
    use locus_kit::fact_source_regrade::{backfill_lax, LaxRepair};
    let f = fixture();
    let source = bits(&row(&f.storage, "drawers", &f.source.id), "adjectiveBitmap");
    plant_fact(&f, MARK_ACTIVE, NO_SOURCE, FILED_ACCESS, whole_floor(FILED_ACCESS), 0);
    plant_fact(&f, MARK_PENDING_MISSING, MISSING_DRAWER, FILED_ACCESS | PENDING_RAW, whole_floor(FILED_ACCESS), 0);
    let filed = with(source & !63, Some(16), None, None);
    plant_fact(&f, HELD_FLOOR, &f.source.id, filed, recording_floor(0, filed) & !PER_FIELD_MARK, 0);
    assert_eq!(backfill_lax(f.storage.as_ref(), 1_800_000_000_000).unwrap(),
        LaxRepair { regraded: 3, fell_back: 0, trail_cleared: 0, trail_cleared_fields: 0 },
        "two marks and the held re-derivation are three written facts; none falls back or is cleared");
    for (id, source_id) in [(MARK_ACTIVE, NO_SOURCE), (MARK_PENDING_MISSING, MISSING_DRAWER)] {
        assert_ne!(bits(&row(&f.storage, "kg_facts", id), "operationalBitmap") & PER_FIELD_MARK, 0, "{id}: marked");
        let marks = regrade_events(&f, id);
        assert_eq!(marks.last().unwrap().reason.as_deref(), Some(mark_reason(source_id).as_str()), "{id}: the mark's reason");
    }
    assert_eq!(KGFact::access_floor_of(bits(&row(&f.storage, "kg_facts", HELD_FLOOR), "operationalBitmap")),
        Some(with(0, Some(16), Some(32), Some(0))), "held: re-derived per field, as on its own");
}

/// A mark that meets an adjective I-22 forbids is refused with the re-grade's
/// refusal, naming no value, and the transaction rolls back: the mark written
/// earlier in the same run, its event and the refused row are all left as they were.
#[test]
fn a_mark_refused_for_an_adjective_i22_forbids_rolls_back_the_marks_earlier_in_the_same_run() {
    use locus_kit::fact_source_regrade::backfill_lax;
    let f = fixture();
    plant_fact(&f, MARK_ACTIVE, NO_SOURCE, FILED_ACCESS, whole_floor(FILED_ACCESS), 0);
    plant_fact(&f, REFUSED_MARK, MISSING_DRAWER, INVALID_ADJECTIVE, whole_floor(FORBIDDEN_FLOOR_ACCESS), 0);
    let marked_before = record(&f.storage, "kg_facts", MARK_ACTIVE);
    let refused_before = record(&f.storage, "kg_facts", REFUSED_MARK);
    let marked_events = events(&f, MARK_ACTIVE).len();
    let audit_before = audit_len(&f);
    match backfill_lax(f.storage.as_ref(), 1_800_000_000_000) {
        Err(StorageError::ConstraintViolation { detail }) => {
            assert!(detail.starts_with(&format!("fact re-grade rejected for {REFUSED_MARK}:")), "{detail}");
            assert!(!detail.contains(&INVALID_ADJECTIVE.to_string()), "the refusal names no value: {detail}");
        }
        other => panic!("expected the typed refusal, got {other:?}"),
    }
    assert_eq!(record(&f.storage, "kg_facts", MARK_ACTIVE), marked_before, "the earlier mark is rolled back with the run");
    assert_eq!(events(&f, MARK_ACTIVE).len(), marked_events, "the earlier mark's event is rolled back too");
    assert_eq!(record(&f.storage, "kg_facts", REFUSED_MARK), refused_before,
        "the refused fact is unchanged, its stored floor included");
    assert_eq!(audit_len(&f), audit_before, "the audit length is unchanged");
}

/// A fact whose source is empty or names no drawer is outside a live correction's
/// scope (its facts are the ones filed under the corrected drawer), so the
/// correction neither marks it nor gives it an event. Only the upgrade marks it.
#[test]
fn a_live_source_correction_never_marks_a_fact_with_no_source() {
    let f = fixture();
    plant_fact(&f, MARK_ACTIVE, NO_SOURCE, FILED_ACCESS, whole_floor(FILED_ACCESS), 0);
    plant_fact(&f, MARK_PENDING_MISSING, MISSING_DRAWER, FILED_ACCESS | PENDING_RAW, whole_floor(FILED_ACCESS), 0);
    let active_before = record(&f.storage, "kg_facts", MARK_ACTIVE);
    let missing_before = record(&f.storage, "kg_facts", MARK_PENDING_MISSING);
    let active_events = events(&f, MARK_ACTIVE).len();
    let missing_events = events(&f, MARK_PENDING_MISSING).len();
    f.estate.mutate_at(&f.source.id, MutationKind::CorrectSensitivity(AdjectiveSensitivity::Restricted), None, MUTATE_NOW).unwrap();
    assert_eq!(record(&f.storage, "kg_facts", MARK_ACTIVE), active_before, "a live write does not mark a fact with no source");
    assert_eq!(events(&f, MARK_ACTIVE).len(), active_events, "and writes no event for it");
    assert_eq!(record(&f.storage, "kg_facts", MARK_PENDING_MISSING), missing_before, "nor one whose drawer is missing");
    assert_eq!(events(&f, MARK_PENDING_MISSING).len(), missing_events, "and no event for it");
}
