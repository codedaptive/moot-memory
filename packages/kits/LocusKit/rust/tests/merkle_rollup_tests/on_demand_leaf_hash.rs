//! The recompute hashes a drawer row filed without a content hash.

use locus_kit::drawer_store::DrawerStore;
use persistence_kit::types::TypedValue;
use std::collections::BTreeMap;
use substrate_types::merkle_root::MerkleRoot;
use uuid::Uuid;
use super::support::{NOW, TempDb, make_estate, node_store_from, make_capture_frame};

// ---------------------------------------------------------------------------
// On-demand leaf hash for pre-existing data
// ---------------------------------------------------------------------------

/// Insert a drawer row via raw storage WITHOUT a content_hash column
/// (simulating pre-existing data). Call recompute_all_merkle_roots.
/// Verify the room root is computed from the on-demand leaf hash.
#[test]
fn on_demand_leaf_hash_for_pre_existing_data() {
    let db = TempDb::new();
    let (estate, store) = make_estate(&db);
    let ns = node_store_from(&store);

    // Capture a seed drawer so the room exists.
    let d1 = estate
        .capture(make_capture_frame("seed", "Science", "Lab"), NOW)
        .unwrap();
    let room_node_id = Uuid::parse_str(&d1.parent_node_id).unwrap();

    // Insert a drawer WITHOUT content_hash (simulates pre-existing data).
    let raw_id = Uuid::new_v4().to_string();
    let storage = store.storage().unwrap();
    let mut vals = BTreeMap::new();
    vals.insert("id".into(), TypedValue::Text(raw_id));
    vals.insert("content".into(), TypedValue::Text("pre-existing drawer content".into()));
    vals.insert("parent_node_id".into(), TypedValue::Text(room_node_id.to_string()));
    vals.insert("addedBy".into(), TypedValue::Text("legacy".into()));
    vals.insert("filedAt".into(), TypedValue::Timestamp(NOW + 10));
    vals.insert("eventTime".into(), TypedValue::Timestamp(NOW + 10));
    vals.insert("embeddingModelID".into(), TypedValue::Text("old-model".into()));
    vals.insert("provenance".into(), TypedValue::Int(0));
    vals.insert("adjectiveBitmap".into(), TypedValue::Int(0));
    vals.insert("operationalBitmap".into(), TypedValue::Int(0));
    vals.insert("lineageID".into(), TypedValue::Text(String::new()));
    vals.insert("udcCode".into(), TypedValue::Text(String::new()));
    // content_hash intentionally omitted
    storage.row_store().insert("drawers", vals).unwrap();

    // Recompute all roots — on-demand leaf hash path must fire.
    estate.recompute_all_merkle_roots(NOW + 20).unwrap();

    let room_node = ns.get_node(room_node_id).unwrap().unwrap();
    assert!(
        room_node.merkle_root.is_some(),
        "room merkle_root must be set after recompute"
    );
    assert_ne!(
        room_node.merkle_root.unwrap(),
        MerkleRoot::EMPTY,
        "room root must not be EMPTY — on-demand leaf hash should have been computed"
    );
}
