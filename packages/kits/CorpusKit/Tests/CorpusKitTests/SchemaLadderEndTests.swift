import Testing
import PersistenceKit
@testable import CorpusKit
import CorpusKitProviders

/// Every schema declaration this target ships has a migration ladder that ends
/// exactly at its declared version (PERSISTENCEKIT_SPEC I-7,
/// `SchemaDeclaration.ladderEndsAtDeclaredVersion`). A ladder that stopped
/// below would let the runner stamp the declared version past operations that
/// never ran. A new declaration joins this list.
@Suite("Schema ladders end at their declared versions")
struct SchemaLadderEndTests {

    @Test func everyLadderEndsAtItsDeclaredVersion() {
        let shipped: [(String, SchemaDeclaration)] = [
            ("BasisStore", BasisStore.schemaDeclaration),
            ("BundleStore", BundleStore.schemaDeclaration),
            ("CorpusDocumentStore", CorpusDocumentStore.schemaDeclaration),
            ("CorpusErasureStore", CorpusErasureStore.schemaDeclaration),
            ("CorpusIndexStateStore", CorpusIndexStateStore.schemaDeclaration),
            ("CorpusIngestAccountingSchema", CorpusIngestAccountingSchema.schemaDeclaration),
            ("CorpusProviderConfigurationStore", CorpusProviderConfigurationStore.schemaDeclaration),
            ("CorpusProviderCountsStore", CorpusProviderCountsStore.schemaDeclaration),
            ("CorpusProviderCoverageStore", CorpusProviderCoverageStore.schemaDeclaration),
            ("CorpusSchemaProfile.attached", CorpusSchemaProfile.attachedDeclaration),
            ("CorpusSchemaProfile.standalone", CorpusSchemaProfile.standaloneDeclaration()),
            ("CorpusSyncEngineStateStore", CorpusSyncEngineStateStore.schemaDeclaration),
            ("InvertedIndexStore", InvertedIndexStore.schemaDeclaration),
            ("RemovedSourceStore", RemovedSourceStore.schemaDeclaration),
            ("WingLexiconStore.payload", WingLexiconStore.payloadSchemaDeclaration),
        ]
        #if CORPUSKIT_STANDALONE_PASSAGES
        // The index configuration store and the passage-indexing profile
        // exist only in the standalone passage build.
        let declarations = shipped + [
            ("CorpusIndexConfigurationStore", CorpusIndexConfigurationStore.schemaDeclaration),
            ("CorpusSchemaProfile.standalone passages", CorpusSchemaProfile.standaloneDeclaration(passageIndexing: true)),
        ]
        #else
        let declarations = shipped
        #endif
        for (name, declaration) in declarations {
            let end = declaration.migrations.map(\.toVersion).max()
            #expect(declaration.ladderEndsAtDeclaredVersion,
                    "\(name): declared \(declaration.version), ladder ends at \(end.map(String.init) ?? "none")")
        }
    }
}
