import Foundation
import MootProductIdentity
import OSLog
import PersistenceKit
import SubstrateLib
import SubstrateTypes
import SubstrateKernel

extension Estate {
    // MARK: - Full recompute

    /// Bottom-up recompute of every Merkle root in the estate.
    ///
    /// Walks the containment tree: for each room, computes the room root
    /// from its drawers; for each wing, computes from its rooms; finally
    /// computes the estate root from its wings. Used after bulk import,
    /// migration, or corruption recovery — not on the normal write path.
    ///
    /// - Parameter now: Deterministic wall-clock for node updated_at.
    public func recomputeAllMerkleRoots(now: Date) async throws {
        guard let rootNode = try await nodeStore.rootNode() else {
            rollupLog.warning("recomputeAllMerkleRoots: estate root node not found")
            return
        }

        let wings = try await nodeStore.childNodes(parentId: rootNode.id)
        for wing in wings {
            let rooms = try await nodeStore.childNodes(parentId: wing.id)
            for room in rooms {
                // Chests first (ADR-027 D1), so the room fold reads fresh roots.
                for chest in try await nodeStore.activeChests(roomId: room.id) {
                    let chestRoot = try await computeChestMerkleRoot(chestNodeId: chest.id)
                    try await nodeStore.updateMerkleRoot(nodeId: chest.id, merkleRoot: chestRoot, now: now)
                }
                let roomRoot = try await computeRoomMerkleRoot(roomNodeId: room.id)
                try await nodeStore.updateMerkleRoot(
                    nodeId: room.id,
                    merkleRoot: roomRoot,
                    now: now
                )
            }
            // Wing root from freshly updated room roots.
            let wingRoot = try await computeWingMerkleRoot(wingNodeId: wing.id)
            try await nodeStore.updateMerkleRoot(
                nodeId: wing.id,
                merkleRoot: wingRoot,
                now: now
            )
        }

        // Estate root from freshly updated wing roots.
        let estateRoot = try await computeEstateOrWingMerkleRoot(parentNodeId: rootNode.id)
        try await nodeStore.updateMerkleRoot(
            nodeId: rootNode.id,
            merkleRoot: estateRoot,
            now: now
        )
    }

    /// Full-tree Merkle rollup for the batch-capture reindex pass.
    ///
    /// Thin alias over `recomputeAllMerkleRoots`. Called after a
    /// `captureBatch` pass that deliberately deferred per-drawer rollup to
    /// avoid O(N²) recomputation during bulk import. Produces the same
    /// result as N incremental `rollupMerkleRoots` calls but in O(N).
    ///
    /// - Parameter now: Deterministic wall-clock for node `updated_at`.
    public func rollupAllMerkleRoots(now: Date) async throws {
        try await recomputeAllMerkleRoots(now: now)
    }
}
