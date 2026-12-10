//! The ledger rename pair: constants, fresh storage, legacy rows, rows under both ids.

use super::*;

// §1 Constants
#[test]
fn constants_pin_the_rename_pair() {
    assert_eq!(VectorStore::KIT_ID, "SynapseKit");
    assert_eq!(VectorStore::schema_declaration().kit_id, VectorStore::KIT_ID);
    assert_eq!(VectorStore::FORMER_KIT_IDS, &["VectorKit"]);
    assert_eq!(VectorRepresentationClaims::KIT_ID, "SynapseKitClaims");
    assert_eq!(
        VectorRepresentationClaims::schema_declaration().kit_id,
        VectorRepresentationClaims::KIT_ID
    );
    assert_eq!(
        VectorRepresentationClaims::FORMER_KIT_IDS,
        &["VectorKitClaims"]
    );
}

// §2 Fresh storage
#[test]
fn fresh_storage_is_a_no_op() {
    let storage = in_memory();
    VectorStore::prepare_schema_ledger(storage.as_ref()).expect("prepare store");
    VectorRepresentationClaims::prepare_schema_ledger(storage.as_ref()).expect("prepare claims");
    assert_eq!(version(storage.as_ref(), VectorStore::KIT_ID), 0);
    assert_eq!(version(storage.as_ref(), "VectorKit"), 0);
    assert_eq!(version(storage.as_ref(), VectorRepresentationClaims::KIT_ID), 0);
    assert_eq!(version(storage.as_ref(), "VectorKitClaims"), 0);
}

// §3 Legacy rows move
#[test]
fn legacy_rows_move_to_the_current_ids() {
    let storage = in_memory();
    seed_ledger(storage.as_ref(), "VectorKit", 6);
    seed_ledger(storage.as_ref(), "VectorKitClaims", 1);

    VectorStore::prepare_schema_ledger(storage.as_ref()).expect("prepare store");
    VectorRepresentationClaims::prepare_schema_ledger(storage.as_ref()).expect("prepare claims");

    assert_eq!(version(storage.as_ref(), VectorStore::KIT_ID), 6);
    assert_eq!(version(storage.as_ref(), "VectorKit"), 0);
    assert_eq!(version(storage.as_ref(), VectorRepresentationClaims::KIT_ID), 1);
    assert_eq!(version(storage.as_ref(), "VectorKitClaims"), 0);

    // A second call finds nothing to move and changes nothing.
    VectorStore::prepare_schema_ledger(storage.as_ref()).expect("second prepare");
    assert_eq!(version(storage.as_ref(), VectorStore::KIT_ID), 6);
}

// §4 Conflict warns and leaves both rows
#[test]
fn rows_under_both_ids_warn_and_are_left_in_place() {
    // Pinned fixture (shared with the CorpusKit pair):
    // `VectorKit` at the current declaration version with one `vectors` row at
    // generation 3, plus a `SynapseKit` ledger row at the same version. Prepare
    // returns `Ok`, both ledger rows keep
    // their versions, and migrate under the current id finds its ladder
    // position there — the row stays at generation 3.
    let conflicted = sqlite_vector_state_after_migrate(true, true);
    assert_eq!(
        conflicted,
        VectorState {
            rows: 1,
            generation: 3,
            new_version: VectorStore::schema_declaration().version,
            old_version: VectorStore::schema_declaration().version,
        }
    );

    // The claims ledger applies the same policy.
    let storage = in_memory();
    seed_ledger(storage.as_ref(), "VectorKitClaims", 1);
    seed_ledger(storage.as_ref(), VectorRepresentationClaims::KIT_ID, 1);
    VectorRepresentationClaims::prepare_schema_ledger(storage.as_ref())
        .expect("conflicted claims ledger still prepares");
    assert_eq!(version(storage.as_ref(), "VectorKitClaims"), 1);
    assert_eq!(version(storage.as_ref(), VectorRepresentationClaims::KIT_ID), 1);
}
