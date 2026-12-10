//! A prepared SQLite estate keeps its generation; an unprepared one replays and folds
//! it to zero.

use super::*;

#[test]
fn prepared_sqlite_estate_keeps_its_generation() {
    let prepared = sqlite_vector_state_after_migrate(true, false);
    assert_eq!(
        prepared,
        VectorState {
            rows: 1,
            generation: 3,
            new_version: VectorStore::schema_declaration().version,
            old_version: 0,
        }
    );
}

#[test]
fn unprepared_sqlite_estate_replays_and_folds_generation_to_zero() {
    // Control: the failure the preparation exists to prevent, observed.
    let replayed = sqlite_vector_state_after_migrate(false, false);
    assert_eq!(
        replayed,
        VectorState {
            rows: 1,
            generation: 0,
            new_version: VectorStore::schema_declaration().version,
            old_version: VectorStore::schema_declaration().version,
        }
    );
}
