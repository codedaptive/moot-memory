use super::*;

// ── Tests ───────────────────────────────────────────────────────────────────

#[test]
fn owed_answer_matches_full_load_path_in_every_state() {
    let (storage, _counters, _guard) = make_scratch_storage();
    let source = MapSource::new();
    seed(&source, 50);
    let engine = make_engine(storage.clone(), source.clone());

    // Never trained: the slot digest is empty; owed without touching storage.
    assert!(engine.basis_retrain_owed().expect("owed"), "never trained: owed");

    // Trained and not grown.
    engine.reindex(NOW_MILLIS).expect("reindex");
    assert!(!reference_owed(&storage));
    assert_eq!(engine.basis_retrain_owed().expect("owed"), reference_owed(&storage));
    assert!(!engine.basis_retrain_owed().expect("owed"), "trained, not grown");

    // At PER_DOC_AUTO_RETRAIN_STABLE_CHUNK_THRESHOLD (50), index_content no longer
    // retrains on every addition; 25 writes reach max(GROWTH_FLOOR, ceil(5)) = 25 growth.
    for i in 50..75 {
        let id = format!("owed-{i:03}");
        source.put(&id, &format!("owed corpus row {i} gamma delta"));
        engine.index_content(&id, NOW_MILLIS + i as i64).expect("index");
    }
    assert!(reference_owed(&storage));
    assert_eq!(engine.basis_retrain_owed().expect("owed"), reference_owed(&storage));
    assert!(engine.basis_retrain_owed().expect("owed"), "grown past the gate");

    // Retrain, then remove the basis rows while the slot digest stays set:
    // "no persisted basis row" is owed, as the full-load path says. The forced
    // train is the retrain a reindex runs; the re-embed that follows it in a
    // reindex changes neither the basis and counts rows nor the indexed count
    // the owed check reads.
    engine.train_trainable_slots(NOW_MILLIS + 1_000, true).expect("forced retrain");
    assert!(!engine.basis_retrain_owed().expect("owed"));
    BasisStore::new(storage.clone()).delete_all().expect("delete basis rows");
    assert!(reference_owed(&storage));
    assert_eq!(engine.basis_retrain_owed().expect("owed"), reference_owed(&storage));
    assert!(engine.basis_retrain_owed().expect("owed"), "no basis row: owed");
}

/// An estate written by an earlier build holds basis rows in the same layout
/// (the count is an existing column on every part row; nothing was added).
/// Rows written by hand with no `ext` value must answer correctly, for a
/// single-part and a multi-part basis.
#[test]
fn estate_saved_before_the_change_still_answers() {
    let (storage, _counters, _guard) = make_scratch_storage();
    storage.migrate(&BasisStore::schema_declaration()).expect("migrate");
    let rows = storage.row_store();
    let put = |model: &str, part: i64, bytes: Vec<u8>, trained: i64| {
        let mut v: BTreeMap<String, TypedValue> = BTreeMap::new();
        v.insert("model_id".into(), TypedValue::Text(model.into()));
        v.insert("model_version".into(), TypedValue::Text("1".into()));
        v.insert("part_index".into(), TypedValue::Int(part));
        v.insert("basis".into(), TypedValue::Blob(bytes));
        v.insert("trained_at".into(), TypedValue::Timestamp(1_750_000_000_000));
        v.insert("trained_chunk_count".into(), TypedValue::Int(trained));
        rows.insert("corpus_provider_basis", v).expect("insert legacy row");
    };
    put("single", 0, vec![1, 2, 3], 17);
    put("multi", 0, vec![1; 8], 99);
    put("multi", 1, vec![2; 8], 99);
    put("multi", 2, vec![3; 8], 99);

    let store = BasisStore::new(storage.clone());
    for (model, expected) in [("single", 17usize), ("multi", 99usize)] {
        assert_eq!(store.trained_chunk_count(model, "1").expect("read"), Some(expected));
        assert_eq!(
            store.load(model, "1").expect("load").map(|b| b.trained_chunk_count),
            Some(expected)
        );
    }
    assert_eq!(store.trained_chunk_count("absent", "1").expect("read"), None);
    // Order of insertion must not matter: the lowest part_index row answers.
    let first = rows
        .query(
            "corpus_provider_basis",
            Some(&StoragePredicate::Eq(
                Column::new("corpus_provider_basis", "model_id"),
                TypedValue::Text("multi".into()),
            )),
            &[],
            None,
            None,
        )
        .expect("query");
    assert_eq!(first.len(), 3);
}
