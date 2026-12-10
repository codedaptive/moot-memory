use crate::error::LocusKitError;
use crate::estate::Estate;
use persistence_kit::predicate::StoragePredicate;
use persistence_kit::types::{Column, TypedValue};
use std::collections::BTreeMap;

/// Drawers table name, local to this module (matches DrawerStoreCore constant).
const T_DRAWERS: &str = "drawers";

impl Estate {
    /// Overwrite the `content` column of a dataset handle drawer with a new
    /// JSON string.
    ///
    /// Used by `patch_dataset_handle_signatures` to persist table and
    /// column signatures into the stored `DatasetHandleContent` JSON without
    /// re-running `capture_dataset_handle`.
    ///
    /// No audit event is appended; no supersession cascade fires. Signature
    /// computation is a deterministic annotation — writing the same content
    /// twice produces the same JSON, so the operation is idempotent.
    ///
    /// - Returns `()` on success.
    /// - Errors:
    ///   - `LocusKitError::DatabaseUnavailable` when `storage()` returns `None`.
    ///   - `LocusKitError::DrawerNotFound` when `drawer_id` does not exist
    ///     (update affected zero rows).
    ///   - `LocusKitError::Storage` carrying the `StorageError` from the
    ///     transaction (its row_store `query` and `update` calls).
    pub fn patch_dataset_handle_content(
        &self,
        drawer_id: &str,
        content: &str,
    ) -> Result<(), LocusKitError> {
        let storage = self.store.storage().ok_or_else(|| {
            LocusKitError::DatabaseUnavailable(
                "patch_dataset_handle_content: storage not available".into(),
            )
        })?;
        let pred = crate::id_binding::text_id_eq(Column::new(T_DRAWERS, "id"), drawer_id);
        // Read the current operationalBitmap and write the content in one
        // serializable transaction, so the content-derived bits (cookbook §2.4.1)
        // are cleared in the same UPDATE as the content-derived columns (§4
        // invariant). A bit a peer set between the read and the write (bit 31
        // `EVER_ACCEPTED`) is never dropped (LOCUSKIT_SPEC § operationalBitmap
        // bit 31, Every writer reads inside its transaction).
        let mut count = 0usize;
        storage
            .transaction(persistence_kit::storage::IsolationLevel::Serializable, &mut |txn| {
                let rows = txn.row_store();
                count = 0;
                let candidates = rows.query(T_DRAWERS, Some(&pred), &[], None, None)?;
                let Some(row) = crate::id_binding::preferred_row(&candidates, "id", drawer_id) else { return Ok(()) };
                let pred = StoragePredicate::Eq(Column::new(T_DRAWERS, "id"), TypedValue::Text(crate::id_binding::storage_id_text(row.get("id")).unwrap_or_default())); // id-binding: stored-row key
                let current_op: i64 = row.get("operationalBitmap")
                    .and_then(|v| match v {
                        TypedValue::Bitmap(n) => Some(*n),
                        TypedValue::Int(n) => Some(*n),
                        _ => None,
                    })
                    .unwrap_or(0);
                // Content changed: clear the content-derived bits (19, 27, 28;
                // factsExtracted) so the span rows are re-encoded, in the same
                // UPDATE that NULLs the content-derived columns below.
                let cleared_op = current_op
                    & !crate::drawer_operational::DrawerFeatureFlags::CLEARED_ON_CONTENT_WRITE;
                let mut values = BTreeMap::new();
                values.insert("content".to_string(), TypedValue::Text(content.to_string()));
                values.insert("operationalBitmap".to_string(), TypedValue::Bitmap(cleared_op));
                // Content changed in place, so the content-derived columns
                // (ssc_facts, subject trio) describe the OLD content. NULL-on-edit
                // in the same statement is the regeneration trigger.
                crate::drawer_store_inmemory::insert_cleared_representation(&mut values);
                count = rows.update(T_DRAWERS, values, &pred)?;
                Ok(())
            })
            .map_err(LocusKitError::Storage)?;
        if count == 0 {
            return Err(LocusKitError::DrawerNotFound {
                id: drawer_id.to_string(),
            });
        }
        Ok(())
    }
}
