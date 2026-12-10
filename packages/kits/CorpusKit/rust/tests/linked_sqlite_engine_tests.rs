//! The linked SQLite engine is the one the Swift port links: SQLCipher 4.16.0 on SQLite 3.53.1.
//!
//! Why these assertions exist. Every CorpusKit test binary must run on the same SQLite and
//! SQLCipher engine that PersistenceKit, EstateEncryption and the Swift port use. One engine across
//! the crates means an estate written by one crate reads back in every other, and the ports agree on
//! the cipher. The vendored engine reaches the Rust crates through rusqlite's `sqlcipher` feature
//! together with the `sqlcipher` path crate (packages/libs/SQLCipher/rust), which compiles the
//! vendored amalgamation.
//!
//! The hazard these assertions catch. A `bundled-sqlcipher*` rusqlite feature, here
//! `bundled-sqlcipher-vendored-openssl`, makes libsqlite3-sys compile its own engine instead of
//! linking the vendored one. Cargo feature unification is crate-graph wide: one
//! `bundled-sqlcipher*` feature anywhere in the graph turns that engine on for every test binary
//! that links rusqlite. The engine a `bundled-sqlcipher*` feature compiles is an older build
//! (SQLite 3.39.4, SQLCipher 4.5.3), and nothing fails to compile when it is linked. These tests
//! read the engine that is actually linked into the binary, on an in-memory connection, so they
//! fail while a `bundled-sqlcipher*` feature is on.
//!
//! The link anchor. This binary names the `sqlcipher` crate with `extern crate sqlcipher;` below.
//! rustc links only a dependency that some code names, so a test binary that names only rusqlite
//! "Swift and Rust mapping"). Naming the crate here makes the vendored engine part of this binary.
//!
//! A deliberate engine bump changes the two constants in this file together with the SQLite floor
//! in EstateEncryption and the engine pin in PersistenceKit. The shape follows GeniusLocusKit's
//! linked_sqlite_engine_tests.rs, which follows EstateEncryption's sqlite_floor_tests.rs (F4 and F5
//! vectors).

// Names the sqlcipher path crate so the vendored engine links into this test binary. The crate
// has no Rust items used here; the import exists for the linker.
extern crate sqlcipher;

use rusqlite::Connection;

/// The linked SQLite version as `rusqlite::version_number()` encodes it: 3.53.1 is 3_053_001. This
/// is the engine the Swift port links.
const LINKED_SQLITE_VERSION: i32 = 3_053_001;

/// The SQLCipher version text `PRAGMA cipher_version` must start with: the vendored SQLCipher
/// 4.16.0. A prefix match leaves room for the "community" suffix SQLCipher appends to its version.
const LINKED_SQLCIPHER_VERSION_PREFIX: &str = "4.16.0";

/// Opens the in-memory connection both assertions run on. An in-memory database needs no file, key or
/// directory, so the check does not depend on any fixture.
fn open_linked_engine() -> Connection {
    persistence_kit::sqlite_open_v2(":memory:", rusqlite::OpenFlags::default())
        .expect("sqlite initialisation refused")
        .expect("open the in-memory connection on the linked engine")
}

/// The linked SQLite is exactly 3.53.1. Opening the connection first proves the linked engine
/// initialises; `version_number` reports the library compiled into this binary. The
/// libsqlite3-sys engine that `bundled-sqlcipher*` compiles reports 3_039_004, which fails here.
#[test]
fn linked_sqlite_version_number_is_3_53_1() {
    let _engine = open_linked_engine();
    assert_eq!(
        rusqlite::version_number(),
        LINKED_SQLITE_VERSION,
        "the linked SQLite is not 3.53.1: a bundled-sqlcipher* rusqlite feature in the crate \
         graph links libsqlite3-sys's own engine instead of the vendored SQLCipher 4.16.0"
    );
}

/// The linked SQLCipher is 4.16.0. `PRAGMA cipher_version` returns the SQLCipher version text for
/// the engine the connection runs on. A build without SQLCipher returns no row, which also fails
/// here, because an estate written on such a build would be plaintext.
#[test]
fn linked_sqlcipher_cipher_version_starts_with_4_16_0() {
    let conn = open_linked_engine();
    let cipher_version: Option<String> = conn
        .query_row("PRAGMA cipher_version", [], |row| row.get(0))
        .expect("PRAGMA cipher_version must return a row: the linked engine is not SQLCipher");
    let cipher_version = cipher_version.expect("PRAGMA cipher_version returned NULL");
    assert!(
        cipher_version.starts_with(LINKED_SQLCIPHER_VERSION_PREFIX),
        "the linked SQLCipher reports {cipher_version:?}, not a 4.16.0 build: a \
         bundled-sqlcipher* rusqlite feature in the crate graph links libsqlite3-sys's own \
         SQLCipher"
    );
}
