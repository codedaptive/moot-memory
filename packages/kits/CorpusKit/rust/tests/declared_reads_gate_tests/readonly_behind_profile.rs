use super::*;

/// C2 pin: a read-only open over an estate whose attached-profile ledger
/// row is one version behind the declaration is refused with `StoreUnavailable`, and
/// nothing is upgraded. The ledger is lowered with a raw connection, as an estate last
/// written by an older build would carry it.
#[test]
fn readonly_open_over_a_behind_profile_ledger_is_store_unavailable() {
    let scratch = ScratchDir::new("declared-reads-behind");
    let path = scratch.file("estate.sqlite3");
    let estate = Uuid::new_v4();
    let source = content_source(&scratch);
    index_attached_estate(&path, estate, &source);

    let connection = persistence_kit::sqlite_open_v2(&path, rusqlite::OpenFlags::default())
        .expect("sqlite initialisation refused")
        .expect("raw connection");
    let lowered = connection
        .execute(
            "UPDATE _storagekit_migrations SET version = version - 1 WHERE kit_id = 'CorpusKitAttached'",
            [],
        )
        .expect("lower the attached profile ledger");
    assert_eq!(lowered, 1, "precondition: the attached profile has one ledger row");
    drop(connection);

    let result = CorpusContentEngine::open_readonly(
        sqlite(&path, estate),
        attached_configuration(),
        source,
        deterministic(),
    );
    assert!(
        matches!(result, Err(CorpusKitError::StoreUnavailable(_))),
        "a behind profile ledger must refuse the read-only open with StoreUnavailable; got {:?}",
        result.err()
    );
}
