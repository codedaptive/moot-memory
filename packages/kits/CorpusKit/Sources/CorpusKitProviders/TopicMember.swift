import Foundation

// One member record in the serialized topic basis (TopicBasis.swift).
struct TopicMember: Codable {
    let id: String; let chestID: String; let revision: Int64; let digest: String
}
