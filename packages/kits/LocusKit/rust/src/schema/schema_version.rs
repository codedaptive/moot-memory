/// Current schema version. Must stay identical to the other port's declaration.
///
/// v25 (snapshot HLC columns). Delta from v24: `+ snapshot_registry.physical_time`,
/// `+ logical_count`, `+ node_id`, int NOT NULL DEFAULT 0: the snapshot HLC at
/// full precision (PERSISTENCEKIT_SPEC B-28). No backfill: a row written before
/// the hop reads 0. The table's declaration is PersistenceKit's
/// `registry_table_declaration`.
///
/// v24 (debt-index cleanup). Delta from v23: `− idx_drawers_span_debt`,
/// `− idx_kg_facts_vector_debt`, `− idx_kg_facts_vector_holders`, the
/// uncollated debt indices the `_bytes` byte-order indices replaced.
///
/// v23 (event time). Delta from v22: `drawers.eventTime`
/// is NOT NULL (the row's event time is the only clock any ordering or window
/// reads; saved time is audit-only) and `idx_drawers_eventTime` indexes it. The
/// hop repairs a NULL event time with the row's creation time before the table
/// is rebuilt to the constraint. Readers substitute nothing.
///
/// v22 (KGFact template mask, ADR-037). Delta from v21: `+ kg_facts.template_bitmap`
/// (i64, one permanent bit per template, default 0).
///
/// v21 (derivation membership). Delta from v20: `+ kg_facts.derivation_result_id`
/// (nullable; legacy rows stay NULL).
///
/// v20 (Distilled Fact Extraction). Delta from v19:
/// `+ fact_extractor_models`, source-grounding and extractor-provenance
/// columns on `kg_facts`, and a rebuildable search projection. Drawer bit 28
/// records extraction completion for the active recipe.
///
/// v19 (Encoder Rerank Program). Delta from v18:
/// `+ encoder_models` (the span-encoder registry, one row per shipped
/// model, one active, marked by bit 0 of `is_active`), `+ drawers.ssc_facts` (the
/// grammar-v1 fact anchors as a text column, NULL until the enrichment
/// stage writes it), `+ operational_bitmap bit 27 = SPAN_INDEXED`;
/// `− adornments`, `− adornment_minters`, `− drawers.adornment`,
/// `− drawers.distilled`, `− distilled_pipeline_version`,
/// `− distilled_token_count`, `− distilled_at`, `− distilled_source_digest`.
/// `subject`, `subject_pipeline_version` and `subject_at` stay.
///
/// Migration policy: seven ladder entries, v10 → v19 → v20 → v21 → v22 → v23 → v24
/// → v25. CE 1.0.35 and 1.0.37 ship schema 10; an estate at 19, 20, 21, 22, 23
/// or 24 receives only the hops above it; development estates written at 11–18
/// never shipped and are brought to a supported version by the SQL surgery
/// script, never by this ladder. The first hop applies only the deltas that
/// survive at 19 (operationalAND, the subject trio, the kg_facts identity
/// trio, idx_drawers_filedAt, the recall_trace attribution trio,
/// encoder_models, ssc_facts) and never creates the v16–v18 adornment or
/// distilled objects. `mootx01 upgrade` decides with `upgrade_path`
/// BEFORE opening the schema so the refusal names the version and the
/// remedy; persistence-kit's runner refuses a stored version inside the
/// ladder's range with no hop starting at it (a ladder hole) on its own.
///
/// Version history (versions before the ladder live in the base CREATE):
/// v2 keys.ext; v3 nodes; v4 parent_node_id replaces wing/room; v5
/// erasure_ledger; v6 tunnels.order_key; v7 drawers.content_hash and the
/// snapshot tables; v8 nodes.merkle_root BLOB; v9 drawers.content_fingerprint;
/// v10 associations natural-key UNIQUE (dedup then index); v11
/// container_fingerprints.operationalAND (AND identity default -1,
/// recomputed at open); v12 subject trio; v13 kg_facts identity trio; v14
/// idx_drawers_filedAt; v15 recall_trace door/composition/laneRanks;
/// v16–v18 adornment and distilled storage, retired at v19; v20 fact
/// extraction; v21 derivation marker; v22 template mask; v23 eventTime NOT
/// NULL and idx_drawers_eventTime; v24 uncollated debt indices dropped; v25
/// snapshot HLC columns.
pub const SCHEMA_VERSION: i32 = 25;
