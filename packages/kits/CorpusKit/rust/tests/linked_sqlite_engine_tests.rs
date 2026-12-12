extern crate sqlcipher;

use std::path::Path;

use rusqlite::Connection;

fn vendored_define(rel: &str, name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libs/SQLCipher/Sources/SQLCipher")
        .join(rel);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    text.lines()
        .find_map(|line| match line.split_whitespace().collect::<Vec<_>>()[..] {
            ["#define", found, value] if found == name => Some(value.trim_matches('"').to_string()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no #define {name} in {}", path.display()))
}

fn open_linked_engine() -> Connection {
    persistence_kit::sqlite_open_v2(":memory:", rusqlite::OpenFlags::default())
        .expect("sqlite initialisation refused")
        .expect("open the in-memory connection on the linked engine")
}

#[test]
fn linked_sqlite_version_number_matches_vendored_amalgamation() {
    let _engine = open_linked_engine();
    let expected: i32 = vendored_define("include/sqlite3.h", "SQLITE_VERSION_NUMBER")
        .parse()
        .expect("SQLITE_VERSION_NUMBER is an integer");
    assert_eq!(
        rusqlite::version_number(),
        expected,
        "the linked SQLite is not the vendored amalgamation's: a bundled-sqlcipher* rusqlite \
         feature in the crate graph links libsqlite3-sys's own engine"
    );
}

#[test]
fn linked_sqlcipher_cipher_version_matches_vendored_amalgamation() {
    let conn = open_linked_engine();
    let cipher_version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .expect("PRAGMA cipher_version must return a row: the linked engine is not SQLCipher");
    let cipher_version = cipher_version.expect("PRAGMA cipher_version returned NULL");
    let expected = format!(
        "{} {}",
        vendored_define("sqlite3.c", "CIPHER_VERSION_NUMBER"),
        vendored_define("sqlite3.c", "CIPHER_VERSION_BUILD")
    );
    assert_eq!(
        cipher_version, expected,
        "the linked SQLCipher is not the vendored amalgamation's: a bundled-sqlcipher* rusqlite \
         feature in the crate graph links libsqlite3-sys's own SQLCipher"
    );
}
