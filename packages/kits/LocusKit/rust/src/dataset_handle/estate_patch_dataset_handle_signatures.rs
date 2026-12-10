use super::DatasetHandleContent;
use crate::drawer::Drawer;
use crate::error::LocusKitError;
use crate::estate::Estate;

impl Estate {
    /// Write computed table and column signatures into an existing dataset
    /// handle drawer without re-running `capture_dataset_handle`.
    ///
    /// Decodes the current `DatasetHandleContent` from `drawer_id`, replaces
    /// `table_signature` and `column_signatures` with the supplied values,
    /// re-encodes to JSON, and writes via `patch_dataset_handle_content`.
    ///
    /// - Returns the refreshed `Drawer` read back after the write.
    /// - Errors:
    ///   - `LocusKitError::DrawerNotFound` when `drawer_id` does not exist.
    ///   - `LocusKitError::InvalidContent` when the stored JSON fails to decode
    ///     as `DatasetHandleContent`.
    ///   - `LocusKitError::Storage` on storage failures.
    pub fn patch_dataset_handle_signatures(
        &self,
        drawer_id: &str,
        table_signature: &str,
        column_signatures: std::collections::HashMap<String, String>,
    ) -> Result<Drawer, LocusKitError> {
        // Read the current drawer to confirm existence and preserve other fields.
        let existing = self
            .store
            .get_drawer(drawer_id)?
            .ok_or_else(|| LocusKitError::DrawerNotFound {
                id: drawer_id.to_string(),
            })?;
        let mut current = DatasetHandleContent::decode(&existing.content)
            .map_err(LocusKitError::InvalidContent)?;

        // Replace the signature fields; all other fields (dataset_id, columns,
        // row_count, source_description) are preserved verbatim.
        current.table_signature = Some(table_signature.to_string());
        current.column_signatures = Some(column_signatures);

        let new_json = current
            .encode()
            .map_err(LocusKitError::InvalidContent)?;
        self.patch_dataset_handle_content(drawer_id, &new_json)?;

        // Clear path: content changed in place so patch_dataset_handle_content
        // already cleared bit 19 (HAS_CURRENT_REPRESENTATION) on the drawer row.
        // AND the post-clear bitmap into the room fingerprint so the distillation
        // sweep does not falsely skip this room.
        //
        // OR is monotone (safe to defer to rebuildAll); AND must be immediate to
        // preserve the under-approximation invariant — a falsely-present bit 19
        // in operationalAND would cause the sweep to skip a room that contains
        // eligible work (cookbook §8.2).
        //
        // `and_into_operational` is a no-op when no fingerprint row exists for
        // the room yet (returns Ok(()) silently), so this is safe to call
        // unconditionally.
        let cleared_op = existing.operational_bitmap
            & !crate::drawer_operational::DrawerFeatureFlags::HAS_CURRENT_REPRESENTATION;
        let resolved = self.store.resolve_node_names(&[existing.parent_node_id.clone()])?;
        let (wing, room) = resolved
            .get(&existing.parent_node_id)
            .map(|(w, r)| (w.as_str(), r.as_str()))
            .unwrap_or(("", ""));
        // Epoch MILLISECONDS — this lands in the container fingerprint's
        // `updatedAt`, a `TypedValue::Timestamp` (millisecond codec).
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        self.store
            .and_in_container_fingerprint(wing, room, cleared_op, now_ms)?;

        // Read back the drawer so the caller has the current storage state.
        self.store
            .get_drawer(drawer_id)?
            .ok_or_else(|| LocusKitError::DrawerNotFound {
                id: drawer_id.to_string(),
            })
    }
}
