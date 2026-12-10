//! `prepare_schema_ledger_for`: move a kit's schema-ledger row to its current id.

use super::*;

// MARK: - Schema-ledger preparation (shared by VectorStore and VectorRepresentationClaims)

/// Move a kit's schema-version ledger row from its former ids to its current
/// id through `Storage::rename_schema_kit` (PERSISTENCEKIT_SPEC I-7a). One
/// implementation for both SynapseKit ledger rows (`VectorStore` and
/// `VectorRepresentationClaims`) so the two never drift on what a conflict
/// means.
///
/// SAFETY: `Conflict` is a warning, not a refusal. Rows under both a former
/// id and the current id mean a runtime already opened the estate under the
/// new id without the rename (the replay this preparation prevents), or the
/// old row was restored by hand. Both rows stay in place, one warning names
/// them, and the caller's `migrate` runs under the current id — whose row
/// already records the ladder position, so no step replays. Refusing here
/// would take away access to an estate's existing data; the GeniusLocusKit
/// capsule applies the same warn-and-leave-rows policy. Only a
/// failed rename call returns an error. The crate has no logging facade, so
/// the warning goes to stderr like CorpusKit's drain-loop diagnostics.
pub(crate) fn prepare_schema_ledger_for(
    storage: &dyn Storage,
    former_kit_ids: &[&str],
    kit_id: &str,
) -> Result<(), SynapseKitError> {
    for former_kit_id in former_kit_ids {
        let outcome = storage
            .rename_schema_kit(former_kit_id, kit_id)
            .map_err(|e| {
                SynapseKitError::StoreUnavailable(format!(
                    "schema-version ledger rename {former_kit_id} → {kit_id} failed: {e:?}"
                ))
            })?;
        match outcome {
            SchemaKitRenameOutcome::Renamed { .. } | SchemaKitRenameOutcome::NoRow => {}
            SchemaKitRenameOutcome::Conflict {
                old_version,
                new_version,
            } => {
                eprintln!(
                    "synapsekit: schema-version ledger carries rows under both {former_kit_id} \
                     (v{old_version}) and {kit_id} (v{new_version}); both left in place, \
                     migrating under {kit_id}"
                );
            }
        }
    }
    Ok(())
}
