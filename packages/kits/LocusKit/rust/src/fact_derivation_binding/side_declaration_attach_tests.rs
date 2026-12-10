use super::FactDerivationBindingStore;
use super::test_support::{side_kit_ids, sqlite_at, Recording, NOW};
use crate::drawer_store::DrawerStore;
use crate::drawer_store_inmemory::InMemoryDrawerStore;
use crate::drawer_store_sqlite::SqliteDrawerStore;
use crate::fact_enumeration::FactCanonicalValueStore;
use crate::recall_rating::RecallRating;
use crate::test_scratch::ScratchDir;

/// B1: an estate holding all three side tables and one rating, reopened
/// on a fresh storage instance, attaches each side declaration and reads
/// its rating back.
#[test]
fn a_reopened_estate_attaches_every_side_declaration() {
    let dir = ScratchDir::new("declared-side-schemas");
    let path = dir.file("estate.sqlite");
    {
        let first = SqliteDrawerStore::from_path(&path, NOW, None, 5.0).expect("first open");
        first.upsert_recall_ratings(&[RecallRating::new("drawer-1", 1.5, 3, "2026-10-28T00:00:00Z")])
            .expect("write a rating");
    }
    {
        let side = sqlite_at(&path);
        side.open(&FactDerivationBindingStore::schema_declaration()).expect("open bindings");
        side.open(&FactCanonicalValueStore::schema_declaration()).expect("open canonical values");
        side.close().unwrap();
    }
    let recording = Recording::over(sqlite_at(&path));
    let store = InMemoryDrawerStore::with_dyn_storage(recording.clone(), NOW, None).expect("reopen");
    let attached = recording.attached();
    for kit in side_kit_ids() {
        assert!(attached.contains(&kit), "open_existing for {kit}; got {attached:?}");
    }
    let ratings = store.recall_ratings(&["drawer-1"]).expect("read ratings");
    assert_eq!(ratings.len(), 1, "the rating reads back");
    assert_eq!(ratings[0].drawer_id, "drawer-1");
    assert_eq!(ratings[0].contests, 3);
}

/// B2: an estate whose ledger names none of the side kits attaches none
/// and opens.
#[test]
fn a_bare_estate_attaches_no_side_declaration() {
    let dir = ScratchDir::new("declared-side-schemas");
    let recording = Recording::over(sqlite_at(&dir.file("bare.sqlite")));
    InMemoryDrawerStore::with_dyn_storage(recording.clone(), NOW, None).expect("a bare estate opens");
    let attached = recording.attached();
    for kit in side_kit_ids() {
        assert!(!attached.contains(&kit), "no open_existing for {kit}; got {attached:?}");
    }
}
