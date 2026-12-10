import CorpusKit
import Foundation
import PersistenceKit
import SubstrateML
import SynapseKit

extension RoomTopicStore {
    public func isCurrent(roomID: String, membershipRevision: String) async throws -> Bool {
        let model = try Self.modelID(roomID: roomID)
        let epoch = try await serving(model)
        return try await load(model, epoch)?.0.membershipRevision == membershipRevision
    }
    public func needsRebuild(roomID: String, currentDocuments: [RoomTopicDocument]) async throws -> Bool {
        let model = try Self.modelID(roomID: roomID)
        let epoch = try await serving(model)
        guard let (old, _) = try await load(model, epoch) else { return currentDocuments.count >= 3 }
        let live = Dictionary(uniqueKeysWithValues: currentDocuments.map { ($0.id, $0) })
        let previous = Set(old.members.map(\.id))
        // Re-bin and changed/revoked source authority cannot wait for drift.
        if old.members.contains(where: { member in
            guard let row = live[member.id] else { return false }
            return row.chestID != member.chestID || row.revision != member.revision || row.digest != member.digest
        }) { return true }
        let delta = previous.symmetricDifference(Set(live.keys)).count
        return delta * 10 >= max(1, old.members.count)
    }

    public func owedRooms(_ rooms: [String: String]) async throws -> [String] {
        var owed: [String] = []
        for (room, revision) in rooms {
            let current = try await isCurrent(roomID: room, membershipRevision: revision)
            if !current { owed.append(room) }
        }
        return owed.sorted()
    }
}
