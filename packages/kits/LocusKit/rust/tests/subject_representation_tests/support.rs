//! Fixtures shared by the subject trio tests: the constants, the in-memory store, the sample drawer.

use locus_kit::drawer::Drawer;
use locus_kit::drawer_store::DrawerStore;
use locus_kit::drawer_store_inmemory::InMemoryDrawerStore;
use uuid::Uuid;

pub(super) const NOW: i64 = 1_700_000_000;
pub(super) const AI_V1: &str = "ai-v1";
pub(super) const MINILLM_V1: &str = "minillm-v1";
const TEST_PARENT: &str = "00000000-0000-4000-8000-000000000001";
pub(super) const TEST_ACTOR: &str = "test-actor";
pub(super) const SAMPLE_SUBJECT: &str =
    "Quarterly planning moved to Thursday; Sarah sends invites Monday; travel plans need updating.";

pub(super) fn new_store() -> InMemoryDrawerStore {
    InMemoryDrawerStore::new(NOW, None).expect("store init")
}

pub(super) fn make_id() -> String {
    Uuid::new_v4().to_string()
}

pub(super) fn sample_drawer(id: &str) -> Drawer {
    let mut d = Drawer::new(
        id,
        "The quarterly planning meeting moved to Thursday. Sarah sends invites Monday.",
        TEST_PARENT,
        "bilby",
        NOW,
        "test-v1",
    );
    // udc_code is required by the gate for expunge paths.
    d.udc_code = "001".to_string();
    d
}

/// Fetch a drawer or panic with its id.
pub(super) fn get(store: &InMemoryDrawerStore, id: &str) -> Drawer {
    store
        .get_drawer(id)
        .expect("get_drawer")
        .unwrap_or_else(|| panic!("drawer {id} must exist"))
}
