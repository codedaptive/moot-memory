//! Shared helpers for the upgrade repair's accepted-floor tests: the SQLite
//! repair estate, filing, below-the-gate writes and row snapshots.

use std::collections::BTreeMap;
use std::sync::Arc;
use crate::scratch::ScratchDir;
use locus_kit::drawer::Drawer;
use locus_kit::drawer_operational::CaptureChannel;
use locus_kit::drawer_store::DrawerStore;
use locus_kit::drawer_store_sqlite::SqliteDrawerStore;
use locus_kit::estate::Estate;
use locus_kit::estate_types::{LatticeAnchor, OwnerCredentials};
use locus_kit::frames::CaptureFrame;
use locus_kit::kg_fact::KGFact;
use persistence_kit::*;

// MARK: The upgrade repair's count of accepted rows outside the trust floor (ruling S-41)

/// The clock of the repair tests, in milliseconds: the SQLite estate and the
/// repair's events are stamped in ms, as the regrade tests stamp theirs.
pub(super) const NOW_MS: i64 = 1_790_000_000_000;

/// An `adjectiveBitmap` with state raw `state` at bits 0-5 and trust raw `trust`
/// at bits 18-23. Sensitivity (bits 6-11) and exportability (bits 12-17) are 0,
/// normal and private, so only the state and the trust vary between rows.
pub(super) fn adjective_at(state: i64, trust: i64) -> i64 {
    state | trust << 18
}

/// Every row of one table, keyed by its id.
pub(super) type Snapshot = BTreeMap<String, BTreeMap<String, TypedValue>>;

/// A SQLite estate in a scratch directory, created by `Estate::create`. The
/// estate and the storage handle hold the connections, and fields drop in
/// declaration order, so both close before `_scratch` removes the directory.
pub(super) struct RepairEstate {
    pub(super) estate: Estate,
    pub(super) storage: Arc<dyn Storage>,
    _scratch: ScratchDir,
}

pub(super) fn repair_estate() -> RepairEstate {
    let scratch = ScratchDir::new("accepted-floor");
    let path = scratch.file("accepted-floor.sqlite");
    let store = Arc::new(SqliteDrawerStore::from_path(&path, NOW_MS, None, 5.0).expect("sqlite store"));
    let estate = Estate::create(store.clone() as Arc<dyn DrawerStore>, OwnerCredentials::new("test-owner"), None).expect("estate");
    let storage = store.storage().expect("storage");
    RepairEstate { estate, storage, _scratch: scratch }
}

/// Files a drawer through the public capture verb.
pub(super) fn file_drawer(f: &RepairEstate, content: &str) -> Drawer {
    f.estate.capture(CaptureFrame::new(content, CaptureChannel::Typed, "tier-cleanup",
        LatticeAnchor::udc("004"), "test-agent", "test-v1"), NOW_MS).expect("capture")
}

/// Files an active fact of `source` through the public verb, carrying the
/// source's access and trust. The state is cleared to Active (raw 0), so the
/// caller writes any other state afterwards, below the write gate.
pub(super) fn file_fact(f: &RepairEstate, id: &str, source: &Drawer) {
    let mut fact = KGFact::new(id.into(), "Maya".into(), "lives in".into(), "Lyon".into(), source.id.clone(), NOW_MS);
    fact.adjective_bitmap = source.adjective_bitmap & !63;
    f.estate.add_kg_fact(&fact).expect("file fact");
}

/// Writes `adjective` onto row `id` of `table`, below the write gate. A row
/// stored before the gate's legal values existed holds such a value, and the
/// repair is the path that meets it.
pub(super) fn write_adjective(storage: &dyn Storage, table: &str, id: &str, adjective: i64) {
    storage.row_store().update(table,
        BTreeMap::from([("adjectiveBitmap".to_string(), TypedValue::Bitmap(adjective))]),
        &StoragePredicate::Eq(Column::new(table, "id"), TypedValue::Text(id.into()))).expect("write adjective");
}

pub(super) fn snapshot(storage: &dyn Storage, table: &str) -> Snapshot {
    storage.row_store().query(table, None, &[], None, None).expect("query").into_iter()
        .map(|row| (id_of(&row.values), row.values))
        .collect()
}

fn id_of(values: &BTreeMap<String, TypedValue>) -> String {
    match values.get("id") {
        Some(TypedValue::Text(id)) => id.clone(),
        other => panic!("a row without a text id: {other:?}"),
    }
}

pub(super) fn adjective_of(values: &BTreeMap<String, TypedValue>) -> i64 {
    match values.get("adjectiveBitmap") {
        Some(TypedValue::Bitmap(bits)) | Some(TypedValue::Int(bits)) => *bits,
        other => panic!("a row without an adjective bitmap: {other:?}"),
    }
}

/// Asserts that `after` holds the rows of `before` unchanged, except the rows
/// named in `rewritten`, and that no row was added or removed.
pub(super) fn assert_only_rewritten(before: &Snapshot, after: &Snapshot, rewritten: &[&str]) {
    assert_eq!(after.keys().collect::<Vec<_>>(), before.keys().collect::<Vec<_>>(), "no row added or removed");
    for (id, row) in before {
        if !rewritten.contains(&id.as_str()) {
            assert_eq!(after.get(id), Some(row), "row {id} is not rewritten");
        }
    }
}
