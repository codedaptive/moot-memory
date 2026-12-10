//! SQLite-backed `DrawerStore` implementation.
//!
//! `SqliteDrawerStore` is a thin public newtype over `DrawerStoreCore` backed
//! by a `SqliteStorage` handle. All verb logic — drawer CRUD, supersession
//! cascade, bitmap mutation paths, tunnel / kg-fact / diary CRUD, recall
//! trace, audit reads, and summary projections — lives once in
//! `DrawerStoreCore`, which delegates every operation through its
//! `Arc<dyn Storage>` handle. Because `SqliteStorage` and `InMemoryStorage`
//! both implement the same `Storage` trait, the entire verb surface works
//! without duplication.
//!
//! ## Backend-identity rule
//!
//! `SqliteDrawerStore` constructs a `SqliteStorage` and hands it directly to
//! `DrawerStoreCore::new`. It does NOT wrap `InMemoryDrawerStore` — that
//! newtype allocates `InMemoryStorage` internally and wrapping it would be
//! semantically wrong (an in-memory estate inside a durable one). Backend
//! identity is visible at the construction site:
//!
//! - `InMemoryDrawerStore` = ephemeral, in-process `InMemoryStorage`
//! - `SqliteDrawerStore` = durable WAL-mode `SqliteStorage`
//!
//! Both newtypes delegate through the same `DrawerStoreCore`, so verb
//! behaviour is byte-identical across backends.
//!
//! ## Why a newtype rather than a type alias
//!
//! A type alias (`type SqliteDrawerStore = InMemoryDrawerStore`) would expose
//! the in-memory constructor as the public API. A newtype hides the inner
//! type, enforces the SQLite-specific constructor (`from_path`), and lets
//! callers import `SqliteDrawerStore` without coupling to
//! `DrawerStoreCore`'s or `InMemoryDrawerStore`'s existence.
//!
//! ## Schema invariants
//!
//! Inherited from `DrawerStoreCore`:
//! - Dates stored as TEXT ISO-8601 (never REAL). PersistenceKit's
//!   SQLite backend serialises `TypedValue::Timestamp` as an ISO-8601
//!   string via its `iso8601()` helper; the schema declares those
//!   columns as `TEXT` (schema invariant).
//! - Boolean state lives in `i64` bitmap columns, never `bool`
//!   columns. No `bool` columns are declared in the LocusKit schema.
//! - Forbidden adjective combinations (I-22 secret+exportable) are
//!   rejected by the write gate (`audit_gate::admit`) before any
//!   projection commits; enforced identically for both backends since
//!   the gate is substrate-level code, not backend-level.
//!
//! ## WAL mode
//!
//! `SqliteStorage::new` sets `PRAGMA journal_mode=WAL` and
//! `PRAGMA synchronous=NORMAL`, matching the spec's durability posture.
//! The connection is serialised behind an `Arc<Mutex<Inner>>` inside
//! `SqliteStorage`; no additional locking is needed here.

use crate::drawer_store_inmemory::DrawerStoreCore;

mod sqlite_drawer_store_constructors;
mod sqlite_drawer_store_drawer_store;

/// WAL-mode SQLite-backed `DrawerStore`. Durable across process restarts.
/// Constructed from a filesystem path; the database file is created if
/// absent. Multiple opens of the same path share the physical WAL log; the
/// single-connection-per-estate model means only one `SqliteDrawerStore`
/// should hold a path at any time (SQLite serialises writes via its own
/// locking when journal_mode=WAL).
///
/// All verb behaviour is identical to `InMemoryDrawerStore` — this type
/// wraps `DrawerStoreCore` directly with a `SqliteStorage` backend, not the
/// `InMemoryDrawerStore` newtype (which allocates `InMemoryStorage`
/// internally and would be semantically wrong here).
pub struct SqliteDrawerStore(DrawerStoreCore);
