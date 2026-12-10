use super::*;

// ── §10 Multiple provider keys coexist ──

#[test]
fn multiple_provider_keys_coexist() {
    let (path, _scratch) = scratch_path();
    let storage = open_storage(&path);
    let store = migrate_and_store(&storage);

    let basis_a = make_basis(50); // 4 parts
    let basis_b = make_basis(32); // 2 parts
    store.upsert(&PersistedBasis {
        model_id: "model-a".to_string(),
        model_version: "1".to_string(),
        basis: basis_a.clone(),
        trained_at_secs: NOW_SECS,
        trained_chunk_count: 1,
    }).expect("upsert model-a");
    store.upsert(&PersistedBasis {
        model_id: "model-b".to_string(),
        model_version: "1".to_string(),
        basis: basis_b.clone(),
        trained_at_secs: NOW_SECS,
        trained_chunk_count: 2,
    }).expect("upsert model-b");

    let loaded_a = store.load("model-a", "1").expect("load-a").expect("model-a basis");
    let loaded_b = store.load("model-b", "1").expect("load-b").expect("model-b basis");
    assert_eq!(loaded_a.basis, basis_a, "model-a basis must load correctly");
    assert_eq!(loaded_b.basis, basis_b, "model-b basis must load correctly");
    assert_eq!(loaded_a.trained_chunk_count, 1);
    assert_eq!(loaded_b.trained_chunk_count, 2);

    // Missing key returns None.
    assert!(store.load("model-c", "1").expect("load-c").is_none());
}

/// SPEC:3769-3773; Swift `upgradedEstateAcceptsMultiPartWrites`.
#[test]
fn upgraded_estate_accepts_multi_part_writes() {
    use persistence_kit::{ColumnDeclaration, SchemaDeclaration, TableDeclaration};
    use std::collections::BTreeMap;

    let (path, _scratch) = scratch_path();
    let storage = open_storage(&path);
    let legacy = SchemaDeclaration::new("CorpusKitBasis", 2, vec![TableDeclaration::new(
        "corpus_provider_basis",
        vec![
            ColumnDeclaration::text("model_id"),
            ColumnDeclaration::text("model_version"),
            ColumnDeclaration::blob("basis"),
            ColumnDeclaration::timestamp("trained_at"),
            ColumnDeclaration::int("trained_chunk_count"),
            ColumnDeclaration::json("ext").nullable(),
        ],
        vec!["model_id".into(), "model_version".into()],
    )]);
    storage.migrate(&legacy).expect("migrate v2");
    let legacy_bytes = make_basis(10);
    storage.row_store().insert("corpus_provider_basis", BTreeMap::from([
        ("model_id".into(), TypedValue::Text(MODEL_ID.into())),
        ("model_version".into(), TypedValue::Text(MODEL_VERSION.into())),
        ("basis".into(), TypedValue::Blob(legacy_bytes.clone())),
        ("trained_at".into(), TypedValue::Timestamp(NOW_SECS * 1000)),
        ("trained_chunk_count".into(), TypedValue::Int(3)),
    ])).expect("insert legacy basis");
    let store = migrate_and_store(&storage);
    let loaded = store.load(MODEL_ID, MODEL_VERSION).expect("load legacy").expect("legacy exists");
    assert_eq!(loaded.basis, legacy_bytes);
    assert_eq!(loaded.trained_at_secs, NOW_SECS);
    assert_eq!(loaded.trained_chunk_count, 3);

    let replacement = make_basis(40);
    store.upsert(&make_row(replacement.clone(), 7)).expect("multi-part upsert");
    let loaded = store.load(MODEL_ID, MODEL_VERSION).expect("load replacement").expect("replacement exists");
    assert_eq!(loaded.basis, replacement);
    assert_eq!(loaded.trained_chunk_count, 7);
    assert_eq!(storage.row_store().count("corpus_provider_basis", None).expect("count parts"), 3);
}
