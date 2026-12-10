use super::SqliteDrawerStore;
use crate::drawer_store_inmemory::DrawerStoreCore;
use crate::error::LocusKitError;
use persistence_kit::storage::{BackendConfiguration, EstateConfiguration};
use persistence_kit::SqliteStorage;
use std::sync::Arc;
use substrate_types::hlc::HLCGenerator;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// SqliteDrawerStore — WAL-mode durable backend.
// ---------------------------------------------------------------------------
//
// Two public constructors:
//
//   from_path       — opens a SQLite estate with the default EstateConfiguration
//                     (cache disabled, plaintext, HMM tagger). Used by tests and
//                     any caller that wants bare SQLite with no cache tier.
//
//   from_path_with_config — opens a SQLite estate with a caller-supplied
//                     EstateConfiguration. The path/busy-timeout fields of the
//                     supplied config's Sqlite backend are authoritative; the
//                     cache_config, encryption_config, and novel_token_tagger
//                     fields are threaded into SqliteStorage, which means
//                     cache_config.enabled=true wraps row_store() in a
//                     CachingRowStore LRU hot tier — exactly what the
//                     InMemory path does. Hosts that want the hot cache ON
//                     (e.g. the moot-mgr resident host) use this constructor.
//
// Both constructors produce an identical DrawerStore verb surface. The only
// difference is whether the underlying SqliteStorage's row_store() is wrapped
// in CachingRowStore.

impl SqliteDrawerStore {
    /// Open (creating if absent) the SQLite estate at `path`.
    ///
    /// `now` seeds the `created_at` / `last_modified` manifest rows on
    /// first open; subsequent opens leave those values unchanged.
    ///
    /// `hlc`: `None` = the estate's shared clock (`estate_clock`), seeded
    /// with `now` at open; `Some(gen)` = installed into that shared clock,
    /// which takes `gen`'s node and advances to at least its state.
    ///
    /// `busy_timeout_secs` is forwarded to SQLite's busy handler; 5.0
    /// is a reasonable default for single-process estates.
    pub fn from_path(
        path: &str,
        now: i64,
        hlc: Option<HLCGenerator>,
        busy_timeout_secs: f64,
    ) -> Result<Self, LocusKitError> {
        // A fresh estate_id is minted here; the manifest stores the canonical
        // estate uuid (written once on first open by DrawerStoreCore) so this
        // transient id is used only to satisfy the EstateConfiguration
        // constructor — the core overwrites estate_uuid from the manifest after
        // population.
        //
        // Cache is disabled (EstateConfiguration::new default). Callers that
        // want the CachingRowStore hot tier should use from_path_with_config.
        let config = EstateConfiguration::new(
            Uuid::new_v4(),
            BackendConfiguration::Sqlite {
                path: path.to_string(),
                busy_timeout_secs,
            },
        );
        // DrawerStoreCore::new is pub(crate) — accessible here because
        // drawer_store_sqlite is in the same LocusKit crate. External crates
        // must use SqliteDrawerStore::from_path / from_path_with_config so the
        // backend is always named at the construction site.
        let storage = SqliteStorage::new(config)
            .map_err(LocusKitError::Storage)?;
        let core = DrawerStoreCore::new(Arc::new(storage), now, hlc)?;
        Ok(SqliteDrawerStore(core))
    }

    /// Open (creating if absent) the SQLite estate at `path`, applying a
    /// caller-supplied `EstateConfiguration`.
    ///
    /// The `Sqlite` backend fields of `config` (path, busy_timeout_secs) are
    /// used to open the database. The `cache_config` field controls whether
    /// `SqliteStorage::row_store` wraps the backing store in a `CachingRowStore`
    /// LRU hot tier — identical to how `InMemoryStorage::row_store` applies the
    /// same predicate (`config.cache_config.enabled`). Pass a config with
    /// `EstateCacheConfig::new(true, ...)` to enable the hot tier; pass the
    /// default `EstateConfiguration` (cache disabled) for the bare path.
    ///
    /// The `encryption_config` and `novel_token_tagger` fields of `config` are
    /// forwarded verbatim into `SqliteStorage`.
    ///
    /// `now` and `hlc` follow the same conventions as `from_path`.
    ///
    /// # Caller responsibility
    ///
    /// The caller is responsible for ensuring `config.backend` is a
    /// `BackendConfiguration::Sqlite` variant whose `path` matches `path`.
    /// `SqliteStorage::new` will return `StorageError::BackendError` if the
    /// backend variant is not `Sqlite`.
    pub fn from_path_with_config(
        config: EstateConfiguration,
        now: i64,
        hlc: Option<HLCGenerator>,
    ) -> Result<Self, LocusKitError> {
        // SqliteStorage::new reads the Sqlite { path, busy_timeout_secs } from
        // config.backend. It also reads config.cache_config: when cache_config.enabled
        // is true, Storage::row_store() wraps the backing SqliteRowStore in a
        // CachingRowStore LRU hot tier. InMemoryStorage::row_store applies the same
        // predicate.
        let storage = SqliteStorage::new(config)
            .map_err(LocusKitError::Storage)?;
        let core = DrawerStoreCore::new(Arc::new(storage), now, hlc)?;
        Ok(SqliteDrawerStore(core))
    }
}
