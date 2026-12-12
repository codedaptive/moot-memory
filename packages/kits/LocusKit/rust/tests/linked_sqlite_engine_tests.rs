use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use persistence_kit::sqlite_open_v2;
use rusqlite::Connection;

const SQLITE_VERSION_DEFINE: &str = "#define SQLITE_VERSION_NUMBER";
const CIPHER_VERSION_DEFINE: &str = "#define CIPHER_VERSION_NUMBER";

fn vendored_source(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libs/SQLCipher/Sources/SQLCipher")
        .join(relative)
}

fn vendored_define_value(relative: &str, define: &str) -> String {
    let path = vendored_source(relative);
    let file = File::open(&path)
        .unwrap_or_else(|err| panic!("cannot open {} to read {define}: {err}", path.display()));
    BufReader::new(file)
        .lines()
        .map(|line| {
            line.unwrap_or_else(|err| {
                panic!("cannot read {} looking for {define}: {err}", path.display())
            })
        })
        .find_map(|line| {
            line.strip_prefix(define)
                .filter(|rest| rest.starts_with(char::is_whitespace))
                .and_then(|rest| rest.split_whitespace().next().map(str::to_owned))
        })
        .unwrap_or_else(|| panic!("{} declares no value for {define}", path.display()))
}

fn open_linked_engine() -> Connection {
    sqlite_open_v2(":memory:", rusqlite::OpenFlags::default())
        .expect("sqlite initialisation refused before the in-memory open")
        .expect("open the in-memory connection on the linked engine")
}

#[test]
fn linked_sqlite_version_number_matches_vendored_header() {
    let token = vendored_define_value("include/sqlite3.h", SQLITE_VERSION_DEFINE);
    let expected: i32 = token.parse().unwrap_or_else(|err| {
        panic!("include/sqlite3.h {SQLITE_VERSION_DEFINE} value {token:?} is not an i32: {err}")
    });
    let _engine = open_linked_engine();
    let found = rusqlite::version_number();
    assert_eq!(
        found, expected,
        "the linked SQLite reports {found}, the vendored header declares {expected}: a \
         bundled-sqlcipher* rusqlite feature in the crate graph links libsqlite3-sys's own engine"
    );
}

#[test]
fn linked_sqlcipher_cipher_version_matches_vendored_amalgamation() {
    let expected = vendored_define_value("sqlite3.c", CIPHER_VERSION_DEFINE);
    let conn = open_linked_engine();
    let cipher_version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .expect("PRAGMA cipher_version must return a row: the linked engine is not SQLCipher");
    let cipher_version = cipher_version.expect("PRAGMA cipher_version returned NULL");
    let found = cipher_version.split_whitespace().next().unwrap_or_default();
    assert_eq!(
        found, expected,
        "the linked SQLCipher reports {cipher_version:?}, the vendored amalgamation declares \
         {expected:?}: a bundled-sqlcipher* rusqlite feature in the crate graph links \
         libsqlite3-sys's own SQLCipher"
    );
}
