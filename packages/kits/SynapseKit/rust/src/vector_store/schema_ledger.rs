//! `VectorStore`: kit identity and schema-ledger preparation.

use super::*;

impl VectorStore {
    /// The kit id this store's schema-version ledger row is keyed by. The
    /// single source for `schema_declaration().kit_id`; `FORMER_KIT_IDS`
    /// lists the ids that row carried under earlier names of the kit.
    pub const KIT_ID: &'static str = "SynapseKit";

    /// Kit ids this store's ledger row carried before `KIT_ID`, oldest first.
    /// Every populated estate opened under a former name still keys its ledger
    /// row by it. `prepare_schema_ledger` moves such a row to `KIT_ID`, and the
    /// GeniusLocusKit capsule reads its pair from here so there is one source.
    pub const FORMER_KIT_IDS: &'static [&'static str] = &["VectorKit"];

    /// Move this store's schema-version ledger row from any id in
    /// `FORMER_KIT_IDS` to `KIT_ID` before `storage.migrate(&schema_declaration())`.
    ///
    /// SECURITY: an absent ledger row under `KIT_ID` makes `migrate` treat a
    /// populated estate as version 0 and replay the whole ladder against the
    /// current layout; on SQLite the v5→v6 step rebuilds `vectors` through a copy table
    /// that folds every row's `generation` to 0 (darkening a swapped estate's
    /// recall) and fails outright when a serving and a shadow row share a key.
    /// Calling this first keeps the ladder from running on a populated estate
    /// that only changed its name. Outcomes per former id: `Renamed` moves the
    /// row (version and applied-at kept); `NoRow` is a fresh estate or one
    /// already carrying the current id, nothing changes; `Conflict` (rows
    /// under both ids) leaves both rows in place, logs one warning naming
    /// both ids and versions, and returns `Ok` — the estate stays openable,
    /// and the following `migrate` reads the ladder position from the
    /// current-id row, so nothing replays. Same policy as the GeniusLocusKit
    /// capsule; the operator resolves the duplicate. Only a failed
    /// rename call (storage error) returns `SynapseKitError::StoreUnavailable`.
    pub fn prepare_schema_ledger(storage: &dyn Storage) -> Result<(), SynapseKitError> {
        prepare_schema_ledger_for(storage, Self::FORMER_KIT_IDS, Self::KIT_ID)
    }
}
