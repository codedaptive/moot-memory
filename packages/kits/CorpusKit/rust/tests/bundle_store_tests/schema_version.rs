use super::*;

#[test]
fn stored_version_3_empty_store_is_refused_and_unchanged() {
    let (scratch, storage) = schema_test_storage("v3-empty");
    storage.migrate(&crate::legacy_corpus_fixture_tests::legacy_bundle_store_v3_declaration()).unwrap();
    let before = sqlite_snapshot(&scratch);
    assert!(before["rows:chunks"].is_empty());
    assert_eq!(storage.current_schema_version_for("CorpusKit").unwrap(), 3);
    assert_v3_columns_unchanged(&scratch);
    assert_legacy_open_refused(&storage, 3);
    assert_eq!(sqlite_snapshot(&scratch), before);
    assert_v3_columns_unchanged(&scratch);
}

#[test]
fn stored_version_3_populated_store_is_refused_and_unchanged() {
    let (scratch, storage) = schema_test_storage("v3-populated");
    storage.migrate(&crate::legacy_corpus_fixture_tests::legacy_bundle_store_v3_declaration()).unwrap();
    let conn = raw_estate_connection(&scratch, rusqlite::OpenFlags::default());
    conn.execute(
        "INSERT INTO chunks (id, source_id, start_offset, length, text, hlc, metadata, created_at, ext, content_hash) VALUES (?1, 'source', 0, 6, 'legacy', ?2, '{\"key\":\"value\"}', '2025-11-05T00:00:00Z', '{\"ext\":1}', X'010203')",
        rusqlite::params!["00000000-0000-4000-8000-000000000001", 72065953408494592_i64],
    ).unwrap();
    conn.execute("INSERT INTO corpus_metadata (source_id, merkle_root) VALUES ('source', X'040506')", []).unwrap();
    let before = sqlite_snapshot(&scratch);
    assert_eq!(before["rows:chunks"].len(), 1);
    assert_eq!(before["rows:corpus_metadata"].len(), 1);
    assert_eq!(storage.current_schema_version_for("CorpusKit").unwrap(), 3);
    assert_v3_columns_unchanged(&scratch);
    assert_legacy_open_refused(&storage, 3);
    assert_eq!(sqlite_snapshot(&scratch), before);
    assert_v3_columns_unchanged(&scratch);
}

#[test]
fn stored_version_4_retired_layout_is_refused_without_recreating_chunks() {
    let (scratch, storage) = schema_test_storage("v4-retired");
    storage.migrate(&SchemaDeclaration::new("CorpusKit", 4, vec![])).unwrap();
    let before = sqlite_snapshot(&scratch);
    assert_eq!(storage.current_schema_version_for("CorpusKit").unwrap(), 4);
    for table in ["chunks", "corpus_metadata"] {
        assert!(!before.contains_key(&format!("columns:{table}")), "{table} must be absent");
    }
    assert_legacy_open_refused(&storage, 4);
    let after = sqlite_snapshot(&scratch);
    for table in ["chunks", "corpus_metadata"] {
        assert!(!after.contains_key(&format!("columns:{table}")), "{table} must not be recreated");
    }
    assert_eq!(after, before);
}

#[test]
fn fresh_store_opens_at_version_5() {
    let _guard = shared_lock();
    let (scratch, storage) = schema_test_storage("v5-fresh");
    let store = BundleStore::open(Arc::clone(&storage)).unwrap();
    assert_eq!(storage.current_schema_version_for("CorpusKit").unwrap(), 5);
    let mut chunk = sample_chunk("full-width", 0, "full width", 1_762_300_800_000);
    chunk.hlc.logical_count = 7;
    chunk.hlc.node_id = -56;
    store.insert(std::slice::from_ref(&chunk), FILED_MILLIS).unwrap();
    assert_eq!(store.get(chunk.id, None).unwrap().unwrap().hlc, chunk.hlc);
    let conn = raw_estate_connection(&scratch, rusqlite::OpenFlags::default());
    assert_eq!(sqlite_columns(&conn, "PRAGMA index_info(idx_chunks_hlc)"), ["physical_time", "logical_count", "node_id", "id"]);
}
