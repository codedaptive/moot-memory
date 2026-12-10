# SynapseKit Changelog

## 2026-11-01: synapse-fixture-provenance-paths: A SynapseKit test fixture no longer names private workspace paths or branch names. The Swift PostgreSQL migration tests now fail when a server is required and missing, and record a skip otherwise, instead of passing silently.

## 2026-10-28: synapse-spec-deps: SynapseKit stops declaring a dependency its Swift code never used, keeps it in Rust for tests only, and its specification, interface and guides list each port's dependencies as the manifests declare them. SynapseKit SPEC and INTERFACE 5.0.4.

## 2026-10-28: synapse-cargo-comment: SynapseKit's manifest comments and guides name SubstrateML as the source of its float-to-fingerprint projection. No behaviour changes.

## 2026-10-28: synapse-pg-projection-comment: SynapseKit's vector store comments describe how each storage backend serves its narrow column reads, and no longer claim a covering index scan. No behaviour changes.

## 2026-10-25: synapse-readme-timestamp: SynapseKit's Rust README now says filed_at_ms is in epoch milliseconds, stored by PersistenceKit as ISO8601 text, matching the code; documentation only.

## 2026-10-25: synapse-twin-names (K-681, K-700): SynapseKit's bulk-ingest regression tests carry the same names and scenarios in Swift and Rust, and the tests that guard behaviour older than the fix are labelled controls, each proven against a deliberately broken build; tests only.

## 2026-10-25: synapse-agents-timestamp: SynapseKit's contributor guide now says correctly that Rust passes filing times in milliseconds (not seconds) and that both ports store them as ISO 8601 text; documentation only.

## 2026-10-25: synapse-logical-position-writes (S-110, S-105): When one batch of vector writes contains several versions of the same vector, only the last one is now kept searchable in both Swift and Rust, and the Rust disk-backed index now replaces older model versions of a vector as Swift does; existing estates need no upgrade, because damaged indexes are already rebuilt from the database on open. SYNAPSEKIT SPEC and INTERFACE 5.0.2.

## 2026-10-25: synapse-merge-logical-position (S-105, S-110): When a vector is re-filed under a new model version, the Rust in-memory search index now replaces the old copy instead of keeping both searchable, matching Swift; two remaining related cases are listed as known gaps for 5.0.2. SYNAPSEKIT SPEC and INTERFACE 5.0.1.

## 2026-10-25: filed-at-ms (S-101): SynapseKit's Rust filing timestamp is now named for the unit it always held: `VectorPayloadInput.filed_at_unix_secs` and the matching parameters become `filed_at_ms`, epoch milliseconds, with tests in both ports confirming millisecond precision survives storage (SYNAPSEKIT SPEC and INTERFACE 5.0.0, breaking rename); CorpusKit's Rust vector writes record the exact millisecond the caller supplied instead of rounding to whole seconds, using the renamed field (CORPUSKIT SPEC and INTERFACE 4.0.5).

## 2026-10-25: synapse-comment-cleanup: SynapseKit comments in both ports now describe the vector store as it behaves today (exact index fallback, stored-value decoding, graph rebuild and shadow-swap tests); no behaviour changes.

## 2026-10-24: synapse-clear-hnsw-parity: Clearing every HNSW graph in SynapseKit now keeps each model's live vector count in the Rust port as it already did in Swift, so the decision of when to build a graph again sees every stored vector. SYNAPSEKIT SPEC/INTERFACE 4.6.1.

## 2026-10-24: synapse-scan-perf: SynapseKit scans float vectors a page at a time instead of decoding every row, and keeps each model's vectors together in the resident array so a model-scoped search touches only its own slots; the on-disk vector cache moves to format 4 and rebuilds itself from the vector table on first open, with no upgrade step. SynapseKit SPEC and INTERFACE 4.6.0.

## 2026-10-24: synapse-flip-guard-test: SynapseKit gains tests in both ports proving that a vector-index load overtaken by a model publish installs nothing, and that searches keep answering exactly from the serving data meanwhile. Tests only; no behaviour change.

## 2026-10-24: synapse-batch-size-tag (K-358): the Swift port's batch-insert latency metric now reports the full number of vectors the caller passed, including those written to a model's building shadow generation, as the Rust port already did. SYNAPSEKIT SPEC and INTERFACE 4.5.1.

## 2026-10-24: synapse-swap-rebuild-retry (K-351, K-513; R-254): when a write lands during a swap's HNSW rebuild and the install guard abandons it, the swap now retries the rebuild, three attempts in all, each reading the latest rows; if all three are overtaken, the model is served from the exact index until a later rebuild. SYNAPSEKIT SPEC and INTERFACE 4.5.0.

## 2026-10-24: synapse-install-guard-gates (K-383, K-384): The specification's memory-accounting section now also names the case where a search-index build is abandoned because a write overtook it. The Rust test for the exact-index build now drives a real concurrent write, so it would catch a build that loses that write. No behaviour changed; SYNAPSEKIT SPEC and INTERFACE 4.4.1.

## 2026-10-24: synapse-write-mirror (K-350, K-352, K-493, R-253): A vector write now updates the in-memory search indexes from the row it actually committed, so concurrent writes to the same key can no longer leave a stale vector being served. Replacing a float vector with a binary one now stops the old float from being returned by any search path and invalidates cached graph membership, in both ports, for single and batch writes; SYNAPSEKIT SPEC and INTERFACE 4.4.0.

## 2026-10-24: synapse-mih-test-name (K-490): the SynapseKit MIH bulk-build equality test is renamed in both ports to say the 25 probes it runs instead of 500; tests only.

## 2026-10-24: test-migration-SynapseKit: SynapseKit's Rust integration tests now build and run as one test program, with telemetry tests each run alone in a child process; Swift tests that only need a stable telemetry setting now share the test lock; the same 383 Rust and 401 Swift tests run; no SPEC or INTERFACE change.

## 2026-10-22: synapse-exact-build-race (K-349, K-348): the exact float-index build never installs an index a write or delete overtook

Swift: `_buildFloatIndexIfAdmitted(modelID:)`, the query-path build of the exact `FloatBruteForceIndex` behind `findNearestFloat` and `findFarthestFloat`, read the model's serving float rows, built the index across an await, then installed it. A delete that landed in that window left the deleted row in the installed index, served wherever the exact index answers (below the HNSW threshold, an L2 or dot request at any size, every farthest request); a write in that window was missing from the index until the next lane drop. The build now takes the K-330 membership stamp (per-model plus store-wide epoch) before its table read and checks it before its install; on a mismatch it installs nothing, its ledger charge is released, and the query answers from the table scan. Rust: `ensure_float_index_built_locked` holds the store lock from the read to the install, so the locked half of a write or delete runs after the install and drops or extends the lane; it was not exposed and has no code change beyond the test-only seam call (the exact build runs the hook with the lock held). Epoch audit, both ports: every float-index drop after a table mutation bumps the membership epoch; the only drops without a bump are `evictFloatIndices` / `evict_float_indices`, which change no row. The test-only install interleave seam gains the `.exactBuild` / `ExactBuild` site. Gates (R-14 twins, same names in both ports): `exactBuildDropsInterleavedDelete`, `exactBuildDropsInterleavedDeleteUnderL2` and `exactBuildKeepsInterleavedWrite` in `HNSWInstallGuardTests.swift`, `exact_build_drops_interleaved_delete`, `exact_build_drops_interleaved_delete_under_l2` and `exact_build_keeps_interleaved_write` in `rust/src/vector_store/hnsw_install_guard_tests.rs`. K-348: the five Rust K-330 gates drop their `gateN_` prefix (`rebuild_keeps_interleaved_write`, `load_keeps_interleaved_write`, `rebuild_drops_interleaved_delete`, `load_drops_interleaved_delete`, `load_does_not_replace_newer_graph`), so every install-guard gate name matches its Swift twin.

SPEC/INTERFACE 4.3.1 (PATCH, code moves to SPEC B-13h; no surface change).

## 2026-10-22: synapse-shadow-write-lanes (K-345, R-251): a shadow-generation float batch no longer drops the serving model's lanes in Rust

Rust: `add_payloads` routed each input to the serving or the shadow generation and fed only the serving binary rows to the resident binary lane, but it chose the float models to invalidate from the whole batch. A float batch into a model's building shadow therefore dropped the serving model's float index, HNSW graph and live float count, cleared its dirty flag (discarding unflushed graph growth) and bumped its HNSW membership epoch, so a rebuild or load in flight abandoned its install. During a reindex every shadow batch made the next serving query rebuild the float index and reload the graph. `add_payloads` now collects the serving inputs once while routing, and both resident lanes read only those; a shadow row lands in the table only. Swift `addPayloads` already split the batch this way and needs no code change. SPEC B-16a gains "A shadow-generation write touches no resident structure of the serving generation." Gates: `shadowBatchKeepsServingGraphResident` in `HNSWInstallGuardTests.swift` and `shadow_batch_keeps_serving_graph_resident` in `rust/src/vector_store/hnsw_install_guard_tests.rs`. Both check that the graph, float index and live count stay resident across a shadow batch, and that a rebuild whose table read a shadow batch overtook still installs (the epoch did not move).

SPEC/INTERFACE 4.3.0 (MINOR, new SPEC B-16a requirement; no surface change).

## 2026-10-22: synapse-hnsw-build-race (K-330): a rebuild or load never installs a graph a write or delete overtook

Both ports: `rebuildHNSWIndex(for:)` / `rebuild_hnsw_index` and the query-path load inside `findNearestFloat` / `find_nearest_float` read the `vectors` table, then install the graph they built. A serving write or delete that landed between the read and the install was lost: the installed graph missed the written row (batch or single-row), or kept the deleted row as a node the HNSW path served. Each model now carries an HNSW membership epoch, and the store a store-wide one. Every serving float32 write bumps the model's epoch before its HNSW mirror, and every HNSW lane drop after a durable mutation (delete, replace, reconcile, batch write, span-vector retire, swap) bumps it before the drop; the all-model clears bump the store-wide epoch. A rebuild or load stamps both before its table read and abandons its install when the stamp changed: it installs and persists nothing, and the next qualifying query loads. A load also installs only when no graph is resident (Rust already did; Swift installed unconditionally), so it never replaces a graph a rebuild installed while it read. Rust `find_nearest_float` falls through to the table scan when a delete dropped the float index while the lock was released for the load, instead of panicking on the absent index. The K-325 mirror comment now names the install guard. Gates: `HNSWInstallGuardTests.swift` and `rust/src/vector_store/hnsw_install_guard_tests.rs` (test-only interleave seam).

SPEC/INTERFACE 4.2.0 (MINOR, SPEC B-13h install guard; no signature change).

## 2026-10-22: synapse-batch-hnsw-drop (K-328): the batch write drops the HNSW lane under every residency hint

Swift: `addPayloads` drops the float index and the HNSW lane of every float32 model the batch touched whatever the residency hint, as Rust `add_payloads` already did and as Swift's delete paths do. Before this, Swift did so only under `.ramResident`. A graph can be resident under `.diskBacked` too (`publishShadowGeneration`, `rebuildHNSWIndex` and the single-row mirror install or grow one whatever the hint), so a `.diskBacked` batch that replaced rows kept a graph holding the old bytes, which `flush()` or compaction could persist. Rust: comment wording only. Gates: `batchWriteAfterSwapDropsResidentGraphUnderDiskBacked` (Swift, `ShadowSwapTests`) and `batch_write_after_swap_drops_resident_graph_under_disk_backed` (Rust, `shadow_swap_tests.rs`).

SPEC/INTERFACE 4.1.1 (PATCH, code moves to SPEC B-13h; no surface change).

## 2026-10-22: synapse-hnsw-mirror-resident (K-325): single-row float writes reach a resident HNSW graph

Both ports: `addPayload` / `add_payload` mirrors a float32 write into the model's resident HNSW graph whether or not the model's float index is built. Before this, the graph mirror sat inside the float-index guard. `publishShadowGeneration` installs a graph without a float index, so a single write made after a swap and before the next float query reached the table but not the graph. The next query then served a graph without the new row, or with a replaced row's old bytes. The float-index mirror and its live count stay inside the guard; the batch path (`addPayloads` / `add_payloads`) is unchanged. Gates: `singleWriteAfterSwapReachesResidentGraph` (Swift, `ShadowSwapTests`) and `single_write_after_swap_reaches_resident_graph` (Rust, `shadow_swap_tests.rs`).

SPEC/INTERFACE 4.1.0 (MINOR, behaviour change, no surface change; SPEC B-13h: graph membership follows every write).

## 2026-10-22: synapse-delete-payload: Rust delete_payload removed (K-320, R-240)


SPEC/INTERFACE 4.0.0 (MAJOR).

## 2026-10-22: synapse-r239-destroy-note: destroy() is the one composed caller of destroyAllVectors

Documentation only, no code. SPEC § 10 and the INTERFACE `destroyAllVectors` / `destroy_all_vectors` entry name GeniusLocusKit's `destroy()` as the one composed caller allowed, because retiring the estate proves exclusive ownership of its vector store (R-239). The prohibition for every other composed path stands.

SPEC/INTERFACE 3.2.0.

## 2026-10-20: hnsw-load-membership: persisted HNSW loads reconcile serving membership

Both ports:
- A query-path load of a persisted HNSW graph inserts every missing serving-generation float row of the model, one row at a time in `(fnv1a64(bytes) ASC, key ASC)` order (B-13b). If any row is inserted, the installed partition is marked dirty so the next `flush()` persists the grown topology (B-13h, R-161).
- The load does not run an inline bulk build or build a first graph without persisted topology; the exact index answers until a swap builds one. Reconciliation is deterministic within a port; cross-port graph identity is a non-goal. BETA compaction converges topology and order, not membership.
- `addPayloads` drops the model's HNSW lane with its float index. The next qualifying query reloads the persisted topology with every batch row; below `hnswThreshold`, output stays identical to sequential writes, while HNSW results are approximate for either write path.

SPEC/INTERFACE 3.1.0.

## 2026-10-18: pg-vector-generation: the v5→v6 vector migration runs on PostgreSQL

Both ports: the v5→v6 hop adds `generation` and widens the `vectors` UNIQUE constraint in place on PostgreSQL, so a v5 PostgreSQL estate opens at v7 instead of failing `MigrationFailed(6)`. SPEC 3.0.1.

## 2026-10-17: one-store-per-storage, step 3: direct construction is test-only

Both ports:
- Swift `VectorStore.init(storage:...)` is `internal`; tests reach it with `@testable import SynapseKit`. `VectorStore.shared(for:sidecarURL:)` is the only public way to a store.
- Rust `new`, `new_with_threshold`, `new_with_deferred_limit`, `new_no_sidecar`, `open`, `open_with_hnsw_threshold` and `with_resident_memory_ledger` compile only under `cfg(test)` or the `test-support` feature. `shared_for` / `open_shared` stay public and build their store through the crate-private `new_with_default_tuning`. The crate enables its own `test-support` for its integration tests through a self dev-dependency.
- A `Storage` conformer used with the lookup must be a reference type, one instance per estate, because the registry keys on instance identity.
- Breaking: consumers that constructed a store directly move to the lookup (production) or to `@testable import` / the `test-support` dev-dependency (tests).

SPEC/INTERFACE 3.0.0.

## 2026-10-17: keyword-literal-like: findByKeyword matches the query literally

Both ports:
- `findByKeyword` / `find_by_keyword` escapes the query with PersistenceKit's `escapeLikeLiteral` / `escape_like_literal` and matches with escape `\`, so `%`, `_` and `\` in the query are ordinary characters. `"a_c"` no longer matches `abc`; `"50%"` no longer matches `50xoff`.
- Behaviour change; signatures unchanged.

SPEC/INTERFACE 2.25.0.

## 2026-10-16: one-store-per-storage, step 1: the store lookup

Both ports:
- `VectorStore.shared(for:sidecarURL:)` / `VectorStore::shared_for` returns the same store for every caller with the same storage instance, keyed on identity and held weakly.
- A second opener asking for a different sidecar is refused with the new `storeConfigurationMismatch` / `StoreConfigurationMismatch`.
- Direct construction stays public for now; consumers move to the lookup next, and construction becomes non-public after that.

SPEC/INTERFACE 2.23.0.

## 2026-10-16: synapsekit-review-items: store defects from the weekly review fixed

Both ports:
- Batch writes rebuild only the touched models' float indexes.
- Replaced rows no longer inflate the live float count or leave stale slots.
- The float table scan breaks ties by distance, vecHash, then key.
- A refused container batch rolls back every row.
- Nothing built while a publish is open outlives it, if the publish rolls back.
- Reclaim no longer races a concurrent begin.
- Float-lane distances saturate to the Int32 range, with NaN → 0.
- Non-finite floats are refused at write with `nonFiniteVector`.
- `notFound` is removed.
- `embedPair` runs inference once.

Test hygiene: the process-wide test lock is held only by the telemetry suites, and a guard test enforces that.

SPEC/INTERFACE 2.22.0.

## 2026-10-16: raw-distance-lossless: float raw distances keep their order in both ports

A float lane's `DenseHit` raw distance is now the f32 distance in lossless
order-preserving integer form in both ports (R-60, SPEC B-13f): Rust no
longer merges distances closer than 1e-4 (it stored the distance × 10 000
truncated), and Swift's raw values for negative dot distances no longer sort
backwards. One encode/decode pair per port; Rust's resident-index
`VectorMatch.distance` rounds like the table scan and Swift. Shared fixture
`Tests/Conformance/float_raw_distance_order.json`, read by both suites.

## 2026-10-16: shadow-reclaim-guard: a building shadow survives reclaim across a reopen

Ruling R-62, both ports. Reclaim keeps every shadow the registry records as
`building`, whichever process began it: writes after a reopen keep routing
into it and are served after publish. Only publish or an explicit abandon
ends it. The per-process open-shadow set and reclaim's cache eviction are
gone. New `buildingShadowGenerations()` / `building_shadow_generations()`
is the method the owning re-embed job is responsible for calling on start to
find an unfinished build; no owner calls it yet, so until one does a building
shadow left by a stopped process keeps taking that model's writes and the
owner's next begin ends it. SPEC 2.20.0 (B-16d), INTERFACE 2.20.0.

## 2026-10-16: storeblockhandle-flake: test lock no longer starves time-limited suites

The Swift StoreBlock suites no longer time out under load: telemetry tests
capture only samples from their own task, and the process-wide test lock
is held only by the telemetry tests that need it.

## 2026-10-16: float-generation-reopen: Rust reads generations from the registry after reopen

After a shadow publish and a cold reopen, the Rust store no longer treats
its empty generation caches as generation 0: float nearest/farthest serve
the current generation, writes land in the serving or building-shadow
generation, and table-scan fallbacks report the real generation. Swift
already behaved this way; both ports carry twin tests.

## 2026-10-16: comment-review-1016: comments describe current behaviour

Weekly comment review sweep in both ports, comment-only: the v7 UNIQUE key
including generation, vecHash-first tie-break order, review and gate labels
removed (test functions lose their label prefixes), misplaced doc blocks

## 2026-10-16: test-tempdir-cleanup: tests clean up their temp files

Every SynapseKit test removes the temp files it creates, pass or fail, in
both ports: Swift tests run under a `.scratchDirectory` trait (per-case
directory removed in `defer`), Rust tests hold `tempfile::TempDir` guards.
A full Rust run in a fresh TMPDIR leaves 0 entries (it left 53, 31 MB).

## 2026-09-04: SYN-CODE-2: VectorKit is SynapseKit

**Branch:** `rename/synapsekit`

The kit is renamed. The old name collided with Apple's MapKit VectorKit
framework. Both ports, the build graph, and every identifier carrying the
kit name changed: the Swift package, product, and module are `SynapseKit`;
the Rust crate is `synapsekit`; `VectorKitError` is `SynapseKitError`; the
OSLog category, the telemetry metric namespace (`synapsekit.*`) and its
`kit` tag, and the two stored schema-version ledger ids (`SynapseKit`,
`SynapseKitClaims`) follow. The store types (`VectorStore`,
`VectorRepresentationClaims`, `VectorPayload`, ...) keep their names: they
name what they hold, not the kit.

Populated estates carry the two ledger ids as stored rows. GeniusLocusKit's
1.4 → 1.5 migration capsule (`StorageLedgerKitIDMigration`, estate format
V1_5) moves them through PersistenceKit's new `renameSchemaKit(from:to:)`
before this kit's ladder runs, so a renamed store never reads version 0 and
never replays its ladder against a v6 layout (the v5 → v6 rebuild folds every
row's generation to 0 and leaves a duplicate ledger row). `mootx01 upgrade`
is the vehicle.

Entries below this line predate the rename and name the kit as it was.

## 2026-06-28: SECFIX-PUNT-VECTOR: Planned security hardening

**Branch:** `secfix/punt-vector`

Two planned security hardening items implemented across Swift and Rust ports.
Framed as planned data-integrity hardening; both findings were internal to
SynapseKit and required no callers to change.

### F1: MIH itemID-collision: distinct co-item vectors now retained independently

**Surfaces:**
- Swift: `MIHIndex` (`MIHIndex.swift`), `BruteForceIndex` (`BruteForceIndex.swift`)
- Rust: `MIHIndex` (`engine/mih.rs`), `BruteForceIndex` (`engine/brute_force.rs`)

The `vectors` table UNIQUE constraint is `(item_id, vector_index, model_id)`.
Two rows sharing `item_id` but differing in `vector_index` or `model_id` are
distinct records (e.g. multi-vector ColBERT encodings or dual-model indexing).
Prior to this change, MIHIndex keyed its internal structures, the band-hash
posting lists (`SubstringTable`), the code dictionary (`codes`), the
candidate heap (`BoundedMaxHeap`), and the deduplication set, on `itemID`
(a `String`) alone. The second `add()` for a co-item sibling silently
overwrote the first, dropping one vector.

**Fix:** all MIH internals now key on the full `VectorRecordKey`
(`itemID + vectorIndex + modelID + modelVersion`), which is already `Hashable`
and `Comparable` in both Swift and Rust. The `keysByItemID` reverse-lookup
map (used only as a bridge for the old `String`-keyed API) is removed.
`BruteForceIndex` sort tie-break is extended from `itemID ASC` to full
`VectorRecordKey ASC` for conformance parity.

**Tests added:**
- Swift (`MIHIndexTests.swift`): `MIHIndex-same-itemID collision fix` suite,
  four tests covering `add` path, `build` path, co-model-id case, and upsert
  contract (same full key replaces; co-item sibling is not evicted).
- Rust (`engine/mih.rs`): three inline tests,
  `same_item_id_distinct_vector_index_both_survive`,
  `same_item_id_via_build_both_survive`, `upsert_same_full_key_replaces_not_sibling`.
- Both ports: deferred-window integration test (see F2 test section) also
  verifies F1 through the merged-snapshot code path.

### F2: Deferred buffer back-pressure: memory-only pending buffer now bounded

**Surfaces:**
- Swift: `VectorStore` (`VectorStore.swift`)
- Rust: `VectorStore` (`vector_store.rs`)

In memory-only deferred-index mode (no sidecar), `addPayloads` accumulates
records in `deferredPendingRecords` / `deferred_pending_records` and defers
all index rebuilds to `publishResidentIndex`. A caller that never calls
`publishResidentIndex` (or does so only at process exit after a very large
burst) could grow the buffer without bound.

**Fix:** a cap `deferredPendingLimit` (default `50_000`, configurable at
`init` for testing) is checked after each `addPayloads` call in deferred
memory-only mode. When the buffer exceeds the cap, `_flushDeferredPending()`
(`flush_deferred_pending` in Rust) performs an intermediate merge and index
rebuild, clears the buffer, and reseeds `deferredLiveKeys` from the new
snapshot. The deferred window stays open: callers observe no mode change.
The sidecar path is excluded (sidecar writes are already bounded per append).

**Tests added:**
- Swift (`BulkIngestTests.swift`): `deferredBufferBackPressureFlushesAndStaysCorrect`,
  uses `deferredPendingLimit: 100` to trigger three flush events during 300
  records in 50-record batches; verifies all items retrievable at distance 0
  after publish.
- Swift (`BulkIngestTests.swift`): `deferredWindowSameItemIDBothSurvive`,
  verifies F1 fix also holds through the deferred merged-snapshot code path.
- Rust (`tests/bulk_ingest_tests.rs`): `deferred_buffer_back_pressure_bounds_memory`,
  same design, `deferred_pending_limit: 100`, 300 records.
- Rust (`tests/bulk_ingest_tests.rs`): `deferred_window_same_item_id_both_survive`.

### Out of scope: vector sidecar at-rest encryption

Finding noted in the security audit: at-rest encryption of the `.vec` sidecar
belongs to the planned encryption feature track (coordinated with CorpusKit
and GeniusLocusKit key management). Not attempted in this fix. The audit note
is preserved in `the maintainer security audit (SynapseKit)`.
