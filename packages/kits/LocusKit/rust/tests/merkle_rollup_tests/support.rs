//! Shared helpers for the Merkle rollup tests: the scratch database, the
//! estate over it, its node store, and the capture frame.

use locus_kit::drawer_operational::CaptureChannel;
use locus_kit::drawer_store::DrawerStore;
use locus_kit::drawer_store_sqlite::SqliteDrawerStore;
use locus_kit::estate::Estate;
use locus_kit::estate_types::{LatticeAnchor, OwnerCredentials};
use locus_kit::frames::CaptureFrame;
use locus_kit::node_store::NodeStore;
use std::sync::Arc;
use crate::scratch::ScratchDir;

pub(super) const NOW: i64 = 1_700_000_000;

// ---------------------------------------------------------------------------
// Test infrastructure
// ---------------------------------------------------------------------------

/// A SQLite path inside a per-test scratch directory. The directory, and the
/// `-wal` / `-shm` siblings inside it, are removed when the guard drops. Bind
/// the guard before any store opened on `path`: locals drop in reverse order,
/// so the store closes before the directory goes.
pub(super) struct TempDb {
    path: String,
    _scratch: ScratchDir,
}

impl TempDb {
    pub(super) fn new() -> Self {
        let scratch = ScratchDir::new("merkle-rollup");
        let path = scratch.file("merkle_rollup_test.db");
        TempDb { path, _scratch: scratch }
    }

    pub(super) fn path(&self) -> &str {
        &self.path
    }
}

pub(super) fn make_estate(db: &TempDb) -> (Estate, Arc<SqliteDrawerStore>) {
    let store = Arc::new(
        SqliteDrawerStore::from_path(db.path(), NOW, None, 5.0).unwrap(),
    );
    let estate = Estate::create(
        store.clone(),
        OwnerCredentials::new("test-merkle"),
        None,
    )
    .unwrap();
    (estate, store)
}

pub(super) fn node_store_from(store: &Arc<SqliteDrawerStore>) -> NodeStore {
    let storage = store.storage().expect("storage must be available");
    NodeStore::new(storage, None)
}

pub(super) fn make_capture_frame(content: &str, wing: &str, room: &str) -> CaptureFrame {
    let mut frame = CaptureFrame::new(
        content,
        CaptureChannel::Typed,
        room,
        LatticeAnchor::udc("001"),
        "test",
        "test-model",
    );
    frame.wing = Some(wing.to_string());
    frame
}
