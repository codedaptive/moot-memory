// Literal legacy layouts for comparison with the live schema, and a
// deterministic packed-hlc BundleStore v3 fixture for migration refusal tests.

import Foundation
import PersistenceKit
import SubstrateTypes
import SynapseKit

@testable import CorpusKit

enum LegacyCorpusFixtures {

    // MARK: - Era declarations (literal, frozen)

    /// CorpusKit BundleStore schema as of v2 (pre content-hash, pre
    /// corpus_metadata).
    static let legacyChunksDeclaration = SchemaDeclaration(
        kitID: "CorpusKit",
        version: 2,
        tables: [
            TableDeclaration(
                name: "chunks",
                columns: [
                    .uuid("id"),
                    .text("source_id", nullable: false),
                    .int("start_offset", nullable: false),
                    .int("length", nullable: false),
                    .text("text", nullable: false),
                    ColumnDeclaration(name: "hlc", type: .hlc, nullable: false),
                    .json("metadata", nullable: false),
                    .timestamp("created_at", nullable: false),
                    .json("ext", nullable: true)
                ],
                primaryKey: ["id"]
            )
        ],
        indices: [
            IndexDeclaration(name: "idx_chunks_source", table: "chunks", columns: ["source_id"]),
            IndexDeclaration(name: "idx_chunks_hlc", table: "chunks", columns: ["hlc"])
        ]
    )

    /// SynapseKit schema as of v3 (pre idx_vectors_filed_at_item).
    static let legacyVectorsDeclaration = SchemaDeclaration(
        kitID: "SynapseKit",
        version: 3,
        tables: [
            TableDeclaration(
                name: "vectors",
                columns: [
                    .uuid("id"),
                    .text("item_id", nullable: false),
                    .int("vector_index", nullable: false),
                    .text("model_id", nullable: false),
                    .text("model_version", nullable: false),
                    .int("kind", nullable: false),
                    .int("dim", nullable: false),
                    .blob("payload", nullable: false),
                    .float("scale", nullable: true),
                    .timestamp("filed_at", nullable: false),
                    .json("ext", nullable: true)
                ],
                primaryKey: ["id"],
                uniqueConstraints: [["item_id", "vector_index", "model_id"]]
            )
        ],
        indices: [
            IndexDeclaration(name: "idx_vectors_item", table: "vectors",
                             columns: ["item_id"], unique: false),
            IndexDeclaration(name: "idx_vectors_model_item", table: "vectors",
                             columns: ["model_id", "item_id"], unique: false)
        ]
    )

    /// CorpusKit BundleStore schema as of v3: the packed-hlc chunks table with
    /// `content_hash` (hashable) and the `corpus_metadata` table. It has NO
    /// full-width stamp columns; `idx_chunks_hlc` is keyed on the packed `hlc`.
    /// Literal, frozen: a v3 standalone store holds exactly this layout, so the
    /// fixture is written out here and never read from `BundleStore.schemaDeclaration`.
    static let legacyBundleStoreV3Declaration = SchemaDeclaration(
        kitID: "CorpusKit",
        version: 3,
        tables: [
            TableDeclaration(
                name: "chunks",
                columns: [
                    .uuid("id"),
                    .text("source_id", nullable: false),
                    .int("start_offset", nullable: false),
                    .int("length", nullable: false),
                    .text("text", nullable: false),
                    ColumnDeclaration(name: "hlc", type: .hlc, nullable: false),
                    .json("metadata", nullable: false),
                    .timestamp("created_at", nullable: false),
                    .json("ext", nullable: true),
                    .blob("content_hash", nullable: true)
                ],
                primaryKey: ["id"],
                appendOnly: false,
                hashable: true
            ),
            TableDeclaration(
                name: "corpus_metadata",
                columns: [
                    .text("source_id", nullable: false),
                    .blob("merkle_root", nullable: true)
                ],
                primaryKey: ["source_id"]
            )
        ],
        indices: [
            IndexDeclaration(name: "idx_chunks_source", table: "chunks", columns: ["source_id"]),
            IndexDeclaration(name: "idx_chunks_hlc", table: "chunks", columns: ["hlc"])
        ]
    )

    /// The combined v7-era corpus-lane declaration, compared with the live layout.
    static var legacyCorpusLaneDeclaration: SchemaDeclaration {
        SchemaDeclaration(
            kitID: "LegacyCorpusLane",
            version: legacyChunksDeclaration.version + legacyVectorsDeclaration.version,
            tables: legacyChunksDeclaration.tables + legacyVectorsDeclaration.tables,
            indices: legacyChunksDeclaration.indices + legacyVectorsDeclaration.indices
        )
    }

    /// The current corpus-lane declaration, from the LIVE
    /// declarations — the comparison target for detection tests.
    static var currentCorpusLaneDeclaration: SchemaDeclaration {
        SchemaDeclaration(
            kitID: "CurrentCorpusLane",
            version: BundleStore.schemaDeclaration.version + VectorStore.schemaDeclaration.version,
            tables: BundleStore.schemaDeclaration.tables + VectorStore.schemaDeclaration.tables,
            indices: BundleStore.schemaDeclaration.indices + VectorStore.schemaDeclaration.indices
        )
    }

    // MARK: - Deterministic legacy content

    static let fixtureNow = Date(timeIntervalSince1970: 1_600_000_000)

    /// The legacy sources and their verbatim text, in insertion order.
    static let legacySources: [(sourceID: String, text: String)] = [
        ("drawer-legacy-1", "First legacy drawer content preserved verbatim in the chunk lane."),
        ("drawer-legacy-2", "Second legacy drawer content, also copied into chunks.")
    ]

    /// The `content_hash` the v3 fixture stores for the legacy source at `index`:
    /// 32 bytes, fixed per source, written as given by the raw row store.
    static func legacyV3ContentHash(at index: Int) -> Data {
        Data(repeating: UInt8(0xA0 + index), count: 32)
    }

    /// The `corpus_metadata.merkle_root` the v3 fixture stores for the legacy source at `index`.
    static func legacyV3MerkleRoot(at index: Int) -> Data {
        Data(repeating: UInt8(0xC0 + index), count: 32)
    }

    /// Populate `storage` with a deterministic v3 standalone store, through the
    /// literal `legacyBundleStoreV3Declaration`: one chunk row per legacy source
    /// (verbatim text, packed `hlc`, fixed `content_hash`) and one
    /// `corpus_metadata` row per source. Rows go through the raw row store, so
    /// the stored `content_hash` is the fixture's bytes.
    static func buildLegacyV3BundleStore(storage: any Storage) async throws {
        try await storage.migrate(to: legacyBundleStoreV3Declaration)
        for (index, source) in legacySources.enumerated() {
            let chunkID = Chunk.deriveID(sourceID: source.sourceID, startOffset: 0, text: source.text)
            _ = try await storage.rowStore.insert(table: "chunks", values: [
                "id": .uuid(chunkID),
                "source_id": .text(source.sourceID),
                "start_offset": .int(0),
                "length": .int(Int64(source.text.count)),
                "text": .text(source.text),
                "hlc": .hlc(HLC(physicalTime: Int64(index + 1), logicalCount: 0, nodeID: 1)),
                "metadata": .json(Data("{}".utf8)),
                "created_at": .timestamp(fixtureNow),
                "ext": .null,
                "content_hash": .blob(legacyV3ContentHash(at: index))
            ])
            _ = try await storage.rowStore.insert(table: "corpus_metadata", values: [
                "source_id": .text(source.sourceID),
                "merkle_root": .blob(legacyV3MerkleRoot(at: index))
            ])
        }
    }
}
