use crate::error::LocusKitError;
use crate::estate::Estate;
use persistence_kit::snapshot_registry;
use persistence_kit::snapshot_registry::{SnapshotAttestation, SnapshotId, SnapshotRecord};
use substrate_types::merkle_root::MerkleRoot;

impl Estate {
    /// Bottom-up recompute of every Merkle root in the estate.
    pub fn recompute_all_merkle_roots(&self, now: i64) -> Result<(), LocusKitError> {
        let node_store = self.node_store_ref()?;

        let root_node = match node_store.root_node()? {
            Some(n) => n,
            None => return Ok(()),
        };

        let wings = node_store.child_nodes(root_node.id)?;
        for wing in &wings {
            let rooms = node_store.child_nodes(wing.id)?;
            for room in &rooms {
                // Chests first (ADR-027 D1), so the room fold reads fresh roots.
                for chest in node_store.active_chests(room.id)? {
                    let chest_root = self.compute_chest_merkle_root(chest.id)?;
                    node_store.update_merkle_root(chest.id, &chest_root, now)?;
                }
                let room_root = self.compute_room_merkle_root(room.id)?;
                node_store.update_merkle_root(room.id, &room_root, now)?;
            }
            let wing_root = self.compute_estate_or_wing_merkle_root(node_store.clone(), wing.id)?;
            node_store.update_merkle_root(wing.id, &wing_root, now)?;
        }

        let estate_root = self.compute_estate_or_wing_merkle_root(node_store.clone(), root_node.id)?;
        node_store.update_merkle_root(root_node.id, &estate_root, now)?;

        Ok(())
    }

    /// Full-tree Merkle rollup for the batch-capture reindex pass.
    ///
    /// Thin alias over `recompute_all_merkle_roots`. Called after a
    /// `capture_batch` pass that deliberately deferred per-drawer rollup to
    /// avoid O(N²) recomputation during bulk import. Produces the same
    /// result as N incremental `rollup_merkle_roots` calls but in O(N).
    ///
    /// - `now`: epoch-seconds wall-clock for node `updated_at`.
    pub fn rollup_all_merkle_roots(&self, now: i64) -> Result<(), LocusKitError> {
        self.recompute_all_merkle_roots(now)
    }

    /// Create a snapshot with Merkle root attestations for every wing
    /// and the estate root, plus any additional attestations from the
    /// composition layer (e.g. CorpusKit roots via GeniusLocusKit).
    ///
    /// Delegates to PersistenceKit's `snapshot_registry::create_snapshot`
    /// for the actual row writes and SnapshotId minting.
    pub fn create_snapshot(
        &self,
        label: Option<&str>,
        now: i64,
        additional_attestations: &[SnapshotAttestation],
    ) -> Result<SnapshotRecord, LocusKitError> {
        let node_store = self.node_store_ref()?;
        // `now` is epoch seconds (Rust verb-layer convention); HLC expects ms.
        // The stamp is drawn before the first write, so an exhausted clock
        // refuses the snapshot with nothing written.
        let hlc = node_store.generate_hlc(now * 1000)?;
        // Barrier: capture defers Merkle rollups off the write path, so node
        // roots may be stale here. Recompute the full tree before attesting so a
        // snapshot always commits the current roots. O(N) but snapshots are rare.
        self.recompute_all_merkle_roots(now)?;

        // Dummy id — PK's create_snapshot mints the real one and stamps
        // each attestation with it before writing.
        let placeholder = SnapshotId::new("");

        let mut attestations: Vec<SnapshotAttestation> = Vec::new();

        if let Some(root_node) = node_store.root_node()? {
            let estate_hex = root_node.merkle_root.unwrap_or(MerkleRoot::EMPTY).hex_string();
            attestations.push(SnapshotAttestation {
                snapshot_id: placeholder.clone(),
                subject_kind: "estate".to_string(),
                subject_id: root_node.id.to_string(),
                merkle_root: estate_hex,
                key_version: None,
            });

            let wings = node_store.child_nodes(root_node.id)?;
            for wing in &wings {
                let wing_hex = wing.merkle_root.unwrap_or(MerkleRoot::EMPTY).hex_string();
                attestations.push(SnapshotAttestation {
                    snapshot_id: placeholder.clone(),
                    subject_kind: "wing".to_string(),
                    subject_id: wing.id.to_string(),
                    merkle_root: wing_hex,
                    key_version: None,
                });
            }
        }

        // Append composition-layer attestations (CorpusKit, etc.).
        attestations.extend_from_slice(additional_attestations);

        let row_store = self.store.storage()
            .ok_or_else(|| LocusKitError::DatabaseUnavailable("no storage".to_string()))?
            .row_store();

        snapshot_registry::create_snapshot(row_store.as_ref(), hlc, label, now, &attestations)
            .map_err(LocusKitError::Storage)
    }
}
