use super::super::*;
use super::support::*;

/// The schema leg: an estate written before the identity columns, at the
/// supported upgrade floor (schema 10), whose `kg_facts` table lacks the
/// identity trio, gains the columns through the v10 → v19 → v20 ladder when
/// the backfill opens it, and its rows migrate. Without the ladder entry this
/// run dies with "no such column: addedBy".
#[test]
fn schema_10_estate_gains_columns_and_migrates() {
    // Bound before the storage handles below, so they close before the
    // scratch directory and the file in it are deleted, on pass or panic.
    let scratch = ScratchDir::new("kgbackfill-migration");
    let path = scratch.path().join("estate.sqlite");

    // The schema-10 shape: identical to the live declaration except
    // `kg_facts` lacks the identity trio and the ladder is empty, so
    // opening records exactly version 10 the way a CE 1.0.x estate on
    // disk is recorded.
    let mut v10 = schema();
    v10.version = crate::schema::SUPPORTED_UPGRADE_FLOOR;
    v10.migrations.clear();
    let post_v10 = [
        "addedBy", "foreignSourceKey", "foreignRecordID", "evidenceQuote",
        "evidenceStart", "evidenceEnd", "evidenceStartUTF8Byte",
        "evidenceEndUTF8Byte", "sourceDigest", "extractorProviderID",
        "extractorModelID", "extractorModelVersion", "extractionSchemaVersion",
        "searchProjection", "searchProjectionVersion",
    ];
    for table in v10.tables.iter_mut().filter(|t| t.name == "kg_facts") {
        table.columns.retain(|c| !post_v10.contains(&c.name.as_str()));
    }
    v10.tables.retain(|table| table.name != "fact_extractor_models");

    {
        let config = EstateConfiguration::new(
            Uuid::new_v4(),
            BackendConfiguration::Sqlite {
                path: path.display().to_string(),
                busy_timeout_secs: 5.0,
            },
        );
        let storage = SqliteStorage::new(config).unwrap();
        storage.open(&v10).unwrap();
        let mut values: BTreeMap<String, TypedValue> = BTreeMap::new();
        values.insert("id".into(), TypedValue::Text("f-host".into()));
        values.insert("subject".into(), TypedValue::Text("fleet".into()));
        values.insert("predicate".into(), TypedValue::Text("works_with".into()));
        values.insert("object".into(), TypedValue::Text("skippy".into()));
        values.insert("sourceDrawerID".into(), TypedValue::Text("mootx01".into()));
        values.insert("adjectiveBitmap".into(), TypedValue::Bitmap(0));
        values.insert("operationalBitmap".into(), TypedValue::Bitmap(0));
        values.insert("provenanceBitmap".into(), TypedValue::Bitmap(0));
        values.insert("filedAt".into(), TypedValue::Timestamp(NOW));
        storage.row_store().insert("kg_facts", values).unwrap();
        let _ = storage.close();
    }

    let config = EstateConfiguration::new(
        Uuid::new_v4(),
        BackendConfiguration::Sqlite {
            path: path.display().to_string(),
            busy_timeout_secs: 5.0,
        },
    );
    let storage = SqliteStorage::new(config).unwrap();
    let report = run(&storage, &null_resolver).unwrap();

    assert_eq!(report.scanned, 1);
    assert_eq!(report.host_identities, 1);
    assert_eq!(report.unclassified, 0);
    let rows = storage
        .row_store()
        .query("kg_facts", None, &[], None, None)
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(text_value(&rows[0], "addedBy"), "mootx01");
    assert!(text_value(&rows[0], "sourceDrawerID").is_empty());
    let _ = storage.close();
}
