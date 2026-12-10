//! The subject debt counter, including a NULL pipeline version (B-21) on SQLite and InMemory.

use locus_kit::adjectives::AdjectiveSensitivity;
use locus_kit::drawer::Drawer;
use locus_kit::drawer_store::DrawerStore;
use locus_kit::drawer_store_sqlite::SqliteDrawerStore;
use persistence_kit::types::TypedValue;
use persistence_kit::Column;
use persistence_kit::StoragePredicate;
use std::collections::BTreeMap;
use crate::scratch::ScratchDir;

use super::support::*;

// ---------------------------------------------------------------------------
// count_missing_subject (the debt counter)
// ---------------------------------------------------------------------------

#[test]
fn count_missing_subject_semantics() {
    let store = new_store();
    // d1: no subject (counts). d2: current-contract subject (does not
    // count). d3: stale-contract subject (counts — regeneration
    // candidate). d4: expunged (does not count — content scrubbed empty,
    // which the predicate excludes).
    let (i1, i2, i3, i4) = (make_id(), make_id(), make_id(), make_id());
    for id in [&i1, &i2, &i3, &i4] {
        store.add_drawer(&sample_drawer(id), NOW).expect("add");
    }
    store
        .set_subject_representation(&i2, "Current-contract subject.", MINILLM_V1, NOW + 100, TEST_ACTOR, None)
        .expect("set d2");
    store
        .set_subject_representation(&i3, "Stale-contract subject.", "ai-v0-legacy", NOW + 100, TEST_ACTOR, None)
        .expect("set d3");
    store
        .expunge_gated(&i4, "test", None, NOW + 200, false, AdjectiveSensitivity::Secret, false)
        .expect("expunge d4");

    let missing = store
        .count_missing_subject(MINILLM_V1)
        .expect("count missing");
    assert_eq!(missing, 2); // i1 (NULL) + i3 (version mismatch)
}

// ---------------------------------------------------------------------------
// count_missing_subject with a NULL pipeline version (LOCUSKIT_SPEC B-21).
// A subject with no pipeline version differs from every producer, so the row
// is debt for each of them. The helper runs on any store; the two tests below
// run it on SQLite and on InMemory.
// ---------------------------------------------------------------------------

const NULL_VERSION_SUBJECT: &str = "Subject written with no pipeline version.";

/// A live drawer carrying a subject and no pipeline version.
fn subject_without_version(id: &str) -> Drawer {
    let mut d = sample_drawer(id);
    d.subject = Some(NULL_VERSION_SUBJECT.to_string());
    d
}

/// The target row must be counted for every producer. Each control then joins
/// the store and must leave the count at 1, so a control that counts fails at
/// its own step, not at the target.
fn assert_null_version_is_debt<S: DrawerStore>(store: &S) {
    let storage = store.storage().expect("storage must be available");
    let by_id = |id: &str| StoragePredicate::Eq(Column::new("drawers", "id"), TypedValue::Text(id.to_string()));
    let missing = |producer: &str| store.count_missing_subject(producer).expect("count_missing_subject");

    let target = make_id();
    store.add_drawer(&subject_without_version(&target), NOW).expect("add target");
    let loaded = store.get_drawer(&target).expect("get_drawer").expect("fixture row must exist");
    assert_eq!(loaded.subject.as_deref(), Some(NULL_VERSION_SUBJECT), "fixture: subject persisted");
    assert!(loaded.subject_pipeline_version.is_none(), "fixture: pipeline version persisted as NULL");
    assert_eq!(missing(AI_V1), 1, "a NULL pipeline version is debt for ai-v1");
    assert_eq!(missing(MINILLM_V1), 1, "a NULL pipeline version is debt for minillm-v1");

    // A row already at the requested producer's version is current: no debt.
    let mut at_version = sample_drawer(&make_id());
    at_version.subject = Some("Current-contract subject.".to_string());
    at_version.subject_pipeline_version = Some(MINILLM_V1.to_string());
    store.add_drawer(&at_version, NOW).expect("add matching-version row");
    assert_eq!(missing(MINILLM_V1), 1, "a matching producer excludes its row");

    // Tombstoned with content intact: the tombstone gate alone excludes it.
    let mut tombstoned = subject_without_version(&make_id());
    tombstoned.tombstoned_at = Some(NOW + 150);
    store.add_drawer(&tombstoned, NOW).expect("add tombstoned row");
    assert_eq!(missing(MINILLM_V1), 1, "a tombstoned row with content excludes");

    // Live with content emptied: the content gate alone excludes it. add_drawer
    // refuses empty content, so the row is emptied in storage after the insert.
    let emptied = make_id();
    store.add_drawer(&subject_without_version(&emptied), NOW).expect("add emptied row");
    let blanked = storage
        .row_store()
        .update(
            "drawers",
            BTreeMap::from([("content".to_string(), TypedValue::Text(String::new()))]),
            &by_id(&emptied),
        )
        .expect("blank content in storage");
    assert_eq!(blanked, 1, "exactly the emptied row was blanked");
    assert_eq!(missing(MINILLM_V1), 1, "a live row with empty content excludes");

    // A missing subject and a stale version keep counting beside it.
    store.add_drawer(&sample_drawer(&make_id()), NOW).expect("add missing-subject row");
    let mut stale = sample_drawer(&make_id());
    stale.subject = Some("Stale-contract subject.".to_string());
    stale.subject_pipeline_version = Some("ai-v0-legacy".to_string());
    store.add_drawer(&stale, NOW).expect("add stale row");
    assert_eq!(missing(MINILLM_V1), 3, "target + missing subject + stale version");
}

#[test]
fn count_missing_subject_null_version_sqlite() {
    let scratch = ScratchDir::new("subject-null-version");
    let store = SqliteDrawerStore::from_path(&scratch.file("subject_null_version.db"), NOW, None, 5.0)
        .expect("sqlite store");
    assert_null_version_is_debt(&store);
}

// Twin by name: SubjectRepresentationTests.countMissingSubjectNullVersionInMemory (R-14).
#[test]
fn count_missing_subject_null_version_in_memory() {
    assert_null_version_is_debt(&new_store());
}
