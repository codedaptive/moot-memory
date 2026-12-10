import Foundation
import CryptoKit
import PersistenceKit

extension DrawerStore {
    /// Protocol-bound facts require the selected local projection and current
    /// source content/context/lifecycle. Legacy unbound rows retain their semantics.
    /// Reads the installed source once per operation. With a source, the probe's
    /// branch 3 and the pointer come from it and LocusKit reads neither GLK table.
    /// With none, the filter reads the GLK format and acceptance data directly
    /// when needed. Source errors propagate.
    public func filterAcceptedFactDerivations(_ facts: [KGFact]) async throws -> [KGFact] {
        let acceptanceSource = factDerivationAcceptanceSource
        return try await filterAcceptedFactDerivations(facts, acceptanceSource: acceptanceSource)
    }

    internal func filterAcceptedFactDerivations(_ facts: [KGFact],
        acceptanceSource: (any FactDerivationAcceptanceSource)?) async throws -> [KGFact] {
        guard !facts.isEmpty else { return [] }
        guard try await FactDerivationBindingStore.hasProtocolSchema(
            storage: storage, acceptanceSource: acceptanceSource) else { return facts }
        var visible: [KGFact] = []
        for fact in facts {
            let factRows = try await storage.rowStore.query(table: "kg_facts",
                where: .eq(Column(table: "kg_facts", name: "id"), .text(fact.id)),
                orderBy: [], limit: 1, offset: nil)
            guard let persisted = factRows.first else { continue }
            let marker = persisted["derivation_result_id"]
            let bindings = try await storage.rowStore.query(table: "fact_derivation_bindings",
                where: .eq(Column(table: "fact_derivation_bindings", name: "id"), .text(fact.id)),
                orderBy: [], limit: 1, offset: nil)
            guard let binding = bindings.first else {
                if marker == nil || marker == .null { visible.append(fact) }
                continue
            }
            guard case .text(let resultID)? = binding["result_id"],
                  marker == nil || marker == .null || marker == .text(resultID),
                  case .text(let workDigest)? = binding["work_key_digest"],
                  case .text(let sourceRevisionDigest)? = binding["source_revision_digest"],
                  case .int(let contentKind)? = binding["content_kind"],
                  let source = try await getDrawer(id: fact.sourceDrawerID),
                  source.isFactExtractionSource,
                  source.contentKind.rawValue == Int(contentKind),
                  fact.sourceDigest == FactDerivationBindingStore.digest(source.content) else { continue }
            if let acceptanceSource {
                let pointer = try await acceptanceSource.acceptancePointer(workKeyDigest: workDigest)
                guard let pointer,
                      pointer.resultID == resultID,
                      pointer.sourceRevisionDigest == sourceRevisionDigest else { continue }
            } else {
                let pointers = try await storage.rowStore.query(table: "derivation_acceptance",
                    where: .eq(Column(table: "derivation_acceptance", name: "work_key_digest"), .text(workDigest)),
                    orderBy: [], limit: 1, offset: nil)
                guard let pointer = pointers.first,
                      pointer["result_id"] == .text(resultID),
                      pointer["source_revision_digest"] == .text(sourceRevisionDigest) else { continue }
            }
            visible.append(fact)
        }
        return visible
    }
}
