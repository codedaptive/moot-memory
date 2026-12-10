use super::*;

// ── §11 Close and reopen (SQLite, second connection) ──

#[test]
fn close_and_reopen_multi_part_round_trip() {
    let (path, _scratch) = scratch_path();
    let basis = make_basis(50);

    // Write on first connection.
    {
        let s = open_storage(&path);
        let store = migrate_and_store(&s);
        store.upsert(&make_row(basis.clone(), 9)).expect("upsert");
        // `s` drops here, closing the connection.
    }

    // Read on a SECOND connection. A declaration lives on the instance that
    // registered it, so the reopened instance registers BasisStore's declaration
    // through `open_existing` before reading (S-205): no DDL, and reads decode by
    // the declared column types. The schema itself was migrated on the first
    // connection.
    let s2 = open_storage(&path);
    s2.open_existing(&BasisStore::schema_declaration())
        .expect("open_existing basis declaration");
    let store2 = BasisStore::with_chunk_limit(s2, TEST_CHUNK_LIMIT);
    let loaded = store2
        .load(MODEL_ID, MODEL_VERSION)
        .expect("load on reopen")
        .expect("basis must survive close+reopen");

    assert_eq!(
        loaded.basis, basis,
        "multi-part basis must survive close+reopen on a second, declared SQLite connection"
    );
    assert_eq!(loaded.trained_chunk_count, 9);
}

/// Upgrade regression: a fielded estate whose ledger reads v3 already holds MULTI-PART bases under the
/// 3-column key; the v3 → v4 rebuild must carry every row's own part_index
/// (copying them all as part 0 collided on the new key and failed the
/// upgrade).
#[test]
fn upgraded_estate_keeps_multi_part_basis_across_v4_rebuild() {
    let (path, _scratch) = scratch_path();
    let storage = open_storage(&path);
    let current = BasisStore::schema_declaration();
    // The v3 shape as the fielded estates carry it: the current table, the
    // ledger at 3, no migrations.
    let ledger_v3 = persistence_kit::SchemaDeclaration { version: 3, migrations: Vec::new(), ..BasisStore::schema_declaration() };
    storage.migrate(&ledger_v3).expect("migrate to v3");
    let basis = make_basis(50); // 4 parts at the 16-byte limit
    BasisStore::with_chunk_limit(storage.clone(), TEST_CHUNK_LIMIT)
        .upsert(&make_row(basis.clone(), 5))
        .expect("upsert at v3");
    let rows = storage.row_store().query("corpus_provider_basis", None, &[], None, None).expect("query");
    assert_eq!(rows.len(), 4);

    // The upgrade: the ledger moves 3 → 4 through the table rebuild.
    storage.migrate(&current).expect("migrate to v4");

    let rows = storage.row_store().query("corpus_provider_basis", None, &[], None, None).expect("query");
    assert_eq!(rows.len(), 4, "every part row survives the rebuild");
    let loaded = BasisStore::with_chunk_limit(storage.clone(), TEST_CHUNK_LIMIT)
        .load(MODEL_ID, MODEL_VERSION)
        .expect("load")
        .expect("basis must exist");
    assert_eq!(loaded.basis, basis, "the multi-part basis reassembles byte for byte after the rebuild");
    assert_eq!(loaded.trained_chunk_count, 5);
}
