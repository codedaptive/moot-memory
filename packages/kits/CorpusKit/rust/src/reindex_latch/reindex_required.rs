// reindex_required.rs: `reindex_required`, one function of 153 lines with its doc comment; it stays whole under the small-files conversion's no-logic-change rule.

use super::reindex_marker_job::{reindex_job_payload, REINDEX_JOB_PRIORITY};
use super::{REINDEX_MANIFEST_KEY, REINDEX_STREAM_ID};
use std::collections::BTreeMap;

// RowStore is NOT explicitly imported — `storage.row_store()` returns
// `Arc<dyn RowStore>` and query()/upsert() dispatch via vtable without the
// trait in scope (dynamic dispatch, not static method resolution).
use persistence_kit::predicate::StoragePredicate;
use persistence_kit::storage::Storage;
use persistence_kit::types::{Column, TypedValue};
use queuekit::backend::QueueBackend;
use queuekit::facade::QueueKit;
use queuekit::job::{Job, JobId, StreamId};
use substrate_types::hlc::HLCGenerator;

/// Mark that a corpus reindex is owed.
///
/// Checks the durable manifest flag first: if a rebuild is already owed,
/// returns `Ok(())` immediately without touching the queue. Otherwise
/// enqueues a marker job on the fixed `"reindex"` stream, reads back once to
/// confirm durability, and writes the estate-manifest flag only when the job
/// exists. No retry loop — one attempt, one verification, then out. N calls
/// from N migration steps produce exactly one queued rebuild.
///
/// because `pending_count_for_stream` counts only `status = 'new'` rows: once
/// the drainer claims the job ('new' → 'cur') or the job completes ('done'),
/// the count returns 0 and a stream-count guard would fire a second enqueue.
///
/// When the enqueue does not take, prints the deferral line to stdout and
/// returns `Ok(())`. The daily maintenance duty heals the miss within a day
/// (REINDEX_REQUIRED_MIGRATION_DESIGN §3.4). A failed pending-count read is
/// not a deferral: it returns the queue's error and leaves the flag clear. A
/// refused marker stamp (`CounterExhausted`, which a fresh generator's first send
/// cannot raise) returns that error the same way, before the job is built.
///
/// Caller preconditions: LocusKit's schema, which declares the `manifest`
/// table, is open on `storage`, and the storage behind `queue` has QueueKit's
/// schema open. CorpusKit never declares LocusKit's table; it only reads and
/// writes the flag row through the caller's open instance.
///
/// # Parameters
///
/// * `queue`      — the estate's shared `queue.sqlite`-backed `QueueKit`; its
///                  storage has QueueKit's schema open.
/// * `storage`    — the estate storage, open and writable, with LocusKit's
///                  schema (its `manifest` table) open on this instance;
///                  `row_store()` is used to read and write the manifest flag.
/// * `now_millis` — the caller's wall-clock in milliseconds. Never call
///                  `SystemTime::now()` inside this function.
pub fn reindex_required<B: QueueBackend>(
    queue: &QueueKit<B>,
    storage: &dyn Storage,
    now_millis: i64,
) -> Result<(), Box<dyn std::error::Error>> {
    let stream = StreamId(REINDEX_STREAM_ID.to_string());

    // Step 0: if the manifest flag is already set, a rebuild is already owed.
    // Return immediately without touching the queue. This is the primary dedupe
    // guard — it closes both the claim-window (job is 'cur', pending_count == 0)
    // and the completion-window (job is 'done', pending_count == 0) that a
    // stream-count-only guard cannot see.
    //
    // The flag is read by VALUE, not by row presence. Step 4 writes "1"; a
    // rebuild that clears the latch by updating the row's value to "0" rather
    // than deleting the row would otherwise leave a row that reads as "set"
    // forever, and this function would never enqueue another rebuild for the
    // life of the estate. Comparing against "1" makes both clearing styles —
    // delete-the-row and zero-the-value — behave identically. Integer 0/1 is
    // accepted alongside text because the manifest column is untyped in SQLite
    // and a writer may bind either representation.
    let key_col = Column::new("manifest", "key");
    let existing_flag = storage
        .row_store()
        .query(
            "manifest",
            Some(&StoragePredicate::Eq(
                key_col,
                TypedValue::Text(REINDEX_MANIFEST_KEY.to_string()),
            )),
            &[],
            Some(1),
            None,
        )
        .map_err(|e| format!("manifest query failed: {e:?}"))?;
    let latch_is_set = match existing_flag.first().and_then(|row| row.get("value")) {
        Some(TypedValue::Text(s)) => s == "1",
        Some(TypedValue::Int(i)) => *i != 0,
        _ => false,
    };
    if latch_is_set {
        // Logs to stderr; this port has no OSLog.
        eprintln!(
            "CorpusReindexLatch: latch already set — rebuild already owed, skipping enqueue"
        );
        return Ok(());
    }

    // from a prior latch call on this upgrade run. If so, skip straight to the
    // bit-set step — the job acts as the durable backstop.
    // A failed count read reaches the caller: reading it as 0 would enqueue a
    // second marker or report a deferral the queue never decided.
    let mut existing_count = queue
        .pending_count_for_stream(&stream)
        .map_err(|e| format!("pending count failed: {e:?}"))?;

    if existing_count == 0 {
        // Step 2: enqueue the reindex marker. Failure is absorbed — the
        // read-back (step 3) is the authoritative check.
        // HLC node 0: upgrade-time stamping is not estate-scoped; an
        // arbitrary low node avoids colliding with the estate's own HLC
        // streams and still produces a monotone timestamp. A fresh generator's first
        // send cannot be refused; a refusal would still pass up here, before the job is
        // built, rather than trap. It is not the best-effort enqueue.
        let mut hlc_gen = HLCGenerator::new(0);
        let stamp = crate::send_hlc::send_hlc(&mut hlc_gen, now_millis)?;

        // Job id: a UUID v4 rendered as 32 lowercase hex characters, no hyphens.
        let id_raw = uuid::Uuid::new_v4()
            .simple()
            .to_string();
        let job = Job {
            id: JobId(id_raw),
            stream_id: stream.clone(),
            submitted_at: stamp,
            priority: REINDEX_JOB_PRIORITY,
            payload: reindex_job_payload(),
            extensions: serde_json::Map::new(),
        };

        // Best-effort: do not propagate an enqueue error. The read-back
        // captures a send that did not take by returning 0 instead of 1.
        let _ = queue.send(&job);

        // Step 3: read back once. A returned-without-error is not proof of
        // a durable row; the pending count IS. A failed read returns its error.
        existing_count = queue
            .pending_count_for_stream(&stream)
            .map_err(|e| format!("pending count failed: {e:?}"))?;
    }

    if existing_count > 0 {
        // Step 4: job confirmed — write the durable manifest flag.
        // Uses the same underlying PersistenceKit row_store().upsert that
        // DrawerStore::set_meta uses internally (manifest is a plain
        // key-value table in the estate SQLite).
        let mut values = BTreeMap::new();
        values.insert(
            "key".to_string(),
            TypedValue::Text(REINDEX_MANIFEST_KEY.to_string()),
        );
        values.insert("value".to_string(), TypedValue::Text("1".to_string()));
        storage
            .row_store()
            .upsert("manifest", values, &["key".to_string()])
            .map_err(|e| format!("manifest upsert failed: {e:?}"))?;
    } else {
        // Step 5: enqueue did not take. Leave the manifest flag clear so the next
        // `mootx01 upgrade` retries. The deferral line goes to stdout with no error
        // marker and no cause (REINDEX_REQUIRED_MIGRATION_DESIGN §3.4).
        println!(
            "  · reindex not scheduled — daily maintenance will rebuild the index.\n    Search results may be incomplete until it completes."
        );
    }

    Ok(())
}
