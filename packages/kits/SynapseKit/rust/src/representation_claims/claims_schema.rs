//! `VectorRepresentationClaims`: the ledger's kit ids, schema ledger and schema.

use super::*;

impl VectorRepresentationClaims {
    /// The kit id this ledger's schema-version row is keyed by. The single
    /// source for `schema_declaration().kit_id`; `FORMER_KIT_IDS` lists the
    /// ids that row carried under earlier names of the kit.
    pub const KIT_ID: &'static str = "SynapseKitClaims";

    /// Kit ids this ledger's schema-version row carried before `KIT_ID`,
    /// oldest first (see
    /// `VectorStore::FORMER_KIT_IDS`). `prepare_schema_ledger` moves such a
    /// row to `KIT_ID`; the GeniusLocusKit capsule reads its pair
    /// from here.
    pub const FORMER_KIT_IDS: &'static [&'static str] = &["VectorKitClaims"];

    /// Move this ledger's schema-version row from any id in `FORMER_KIT_IDS`
    /// to `KIT_ID` before `storage.migrate(&schema_declaration())`.
    ///
    /// SECURITY: without the rename a populated estate is treated as version
    /// 0 under the new id and the ladder replays over its rows, leaving a
    /// duplicate ledger row under the old id. Same outcomes as
    /// `VectorStore::prepare_schema_ledger`: `Renamed` and `NoRow` pass;
    /// `Conflict` (rows under both ids) leaves both rows in place, logs one
    /// warning, and returns `Ok` so the estate stays openable and `migrate`
    /// runs under the current id without replaying. Only a failed rename call
    /// returns `SynapseKitError::StoreUnavailable`.
    pub fn prepare_schema_ledger(storage: &dyn Storage) -> Result<(), SynapseKitError> {
        crate::vector_store::prepare_schema_ledger_for(storage, Self::FORMER_KIT_IDS, Self::KIT_ID)
    }

    /// Additive ledger schema. Applied via `storage.migrate(..)` like the
    /// other sidecar declarations; not part of any composite schema until
    /// the attached-profile composition adopts it.
    pub fn schema_declaration() -> SchemaDeclaration {
        SchemaDeclaration::new(
            Self::KIT_ID,
            1,
            vec![TableDeclaration::new(
                "vector_rep_claims",
                vec![
                    ColumnDeclaration::text("model_id"),
                    ColumnDeclaration::text("model_version"),
                    ColumnDeclaration::int("vector_index"),
                    // The claiming lane, e.g. "corpus" or "glk-encode".
                    ColumnDeclaration::text("consumer"),
                    ColumnDeclaration::timestamp("claimed_at"),
                ],
                vec![
                    "model_id".to_string(),
                    "model_version".to_string(),
                    "vector_index".to_string(),
                    "consumer".to_string(),
                ],
            )],
        )
        .with_indices(vec![IndexDeclaration::new(
            "idx_vector_rep_claims_consumer",
            "vector_rep_claims",
            vec!["consumer".to_string()],
        )])
    }
}
