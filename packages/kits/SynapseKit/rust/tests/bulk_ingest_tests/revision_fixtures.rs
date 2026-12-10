//! The revision fixtures: two versions of one key, fillers, the live slots of a key
//! and the checks that one live final revision is published.

use super::*;

// ── Memory-only revision of one logical position ──────────────────────────────
//
// Each test in memory_only_revisions.rs makes v1 resident first (an immediate write, outside any
// deferred window), then writes v2 of the same logical position (item_id,
// vector_index, model_id) through one write path. The logical position excludes
// model_version, so v2 replaces v1: exactly one live slot must remain, holding
// v2 (SPEC B-3b, B-3e). The four tests cover the four write paths that can land
// v2 on a resident snapshot that already holds v1.

/// Model version 1 of the logical position, payload Engram(0,0,0,0).
pub(super) fn versioned_v1() -> VectorPayloadInput {
    VectorPayloadInput {
        item_id: "versioned".to_string(),
        vector_index: 0,
        payload: VectorPayload::from_engram(&Engram::new(0, 0, 0, 0)),
        model_id: "test-model".to_string(),
        model_version: "1".to_string(),
        filed_at_ms: FILED_AT,
    }
}

/// Model version 2 of the logical position, payload Engram(7,0,0,0). Hamming
/// distance 0 from the probe Engram(7,0,0,0) and 3 from the zero probe.
pub(super) fn versioned_v2() -> VectorPayloadInput {
    VectorPayloadInput {
        item_id: "versioned".to_string(),
        vector_index: 0,
        payload: VectorPayload::from_engram(&Engram::new(7, 0, 0, 0)),
        model_id: "test-model".to_string(),
        model_version: "2".to_string(),
        filed_at_ms: FILED_AT,
    }
}

/// `count` filler records in `filler-model`. The model differs from
/// `test-model`, so no query for the versioned position can return them. Every
/// filler has a distinct logical position, so last-wins dedup keeps all of them.
pub(super) fn fillers(count: usize) -> Vec<VectorPayloadInput> {
    (0..count)
        .map(|i| VectorPayloadInput {
            item_id: format!("filler-{i}"),
            vector_index: 0,
            payload: VectorPayload::from_engram(&Engram::new(i as u64 + 1, 0, 0, 0)),
            model_id: "filler-model".to_string(),
            model_version: "1".to_string(),
            filed_at_ms: FILED_AT,
        })
        .collect()
}

/// The live (non-tombstoned) resident slots of `versioned` / `test-model`, as
/// `(item_id, vector_index, model_id, model_version)` in slot order. A slot is
/// live when it is not tombstoned, whether or not its physical slot is still in
/// the array, so a replaced revision drops out here.
pub(super) fn live_versioned_slots(store: &VectorStore) -> Vec<(String, u32, String, String)> {
    let snap = store.resident_snapshot_for_testing();
    (0..snap.count)
        .filter(|&i| !snap.is_tombstoned(i))
        .map(|i| &snap.keys[i])
        .filter(|k| k.item_id == "versioned" && k.model_id == "test-model")
        .map(|k| {
            (
                k.item_id.clone(),
                k.vector_index,
                k.model_id.clone(),
                k.model_version.clone(),
            )
        })
        .collect()
}

/// The pre-publish state of the back-pressure path, asserted before
/// `publish_resident_index`. The flush has already merged v2 into the resident
/// snapshot, so one live slot holds v2 and the v2 probe finds it at distance 0.
/// Without the flush the snapshot would still show only v1 (model_version "1").
pub(super) fn assert_flushed_revision_before_publish(store: &VectorStore) {
    let live = live_versioned_slots(store);
    assert_eq!(
        live.len(),
        1,
        "before publish: exactly one live slot must hold versioned/test-model; live slots: {live:?}"
    );
    assert_eq!(
        live[0].3, "2",
        "before publish: the live slot must hold model_version \"2\"; live slots: {live:?}"
    );

    let at_v2 = store
        .find_nearest(&Engram::new(7, 0, 0, 0), "test-model", 10)
        .expect("find at v2 payload");
    assert_eq!(
        at_v2.len(),
        1,
        "before publish: query at the v2 payload must return 1 hit; got {} hits: {at_v2:?}",
        at_v2.len()
    );
    assert_eq!(at_v2[0].item_id, "versioned");
    assert_eq!(at_v2[0].distance, 0);
}

/// The post-write contract, asserted after the final write or publish: exactly
/// one live slot for the position, holding model_version "2", and a query sees
/// only that payload. Failure messages carry the live slots and the hit lists.
pub(super) fn assert_one_live_final_revision(store: &VectorStore) {
    let live = live_versioned_slots(store);
    assert_eq!(
        live.len(),
        1,
        "exactly one live slot must hold versioned/test-model; live slots: {live:?}"
    );
    assert_eq!(
        live[0].3, "2",
        "the live slot must hold model_version \"2\"; live slots: {live:?}"
    );

    let at_v2 = store
        .find_nearest(&Engram::new(7, 0, 0, 0), "test-model", 10)
        .expect("find at v2 payload");
    assert_eq!(
        at_v2.len(),
        1,
        "query at the v2 payload must return 1 hit; got {} hits: {at_v2:?}",
        at_v2.len()
    );
    assert_eq!(at_v2[0].item_id, "versioned");
    assert_eq!(at_v2[0].distance, 0);

    let at_zero = store
        .find_nearest(&Engram::new(0, 0, 0, 0), "test-model", 10)
        .expect("find at zero probe");
    assert_eq!(
        at_zero.len(),
        1,
        "query at the zero probe must return 1 hit (v2 at distance 3); got {} hits: {at_zero:?}",
        at_zero.len()
    );
    assert_eq!(at_zero[0].item_id, "versioned");
    assert_eq!(at_zero[0].distance, 3);
}
