// await_ingest_drain.rs: `Corpus::await_ingest_drain`, the synchronous encode drain barrier.

use super::*;

impl Corpus {
    /// Block until the corpus's ingest queue has fully drained — every enqueued
    /// encode job processed and replied. A batch's installed `on_encoded` callback
    /// runs in the process draining it, with the pass's encode-end instant, before
    /// terminal replies. Returns immediately
    /// when no queue is mounted.
    /// SYNCHRONOUS PUMP barrier: runs alongside the background worker; both use
    /// the same claim-then-reply transitions, so a job is claimed by only one drainer.
    pub fn await_ingest_drain(&self) -> CorpusKitResult<()> {
        // Share the facade handle (drops the lock before pumping).
        let queue = {
            let guard = self.ingest_queue.lock().map_err(|_| {
                CorpusKitError::StoreUnavailable("ingest queue lock poisoned".into())
            })?;
            match guard.as_ref() {
                Some(s) => Arc::clone(&s.queue),
                None => return Ok(()),
            }
        };
        // Pump until a pass processes nothing, then confirm both frontiers clear.
        loop {
            if self.drain_with_queue(&queue)? == 0 {
                break;
            }
        }
        // shared per-estate queue.sqlite also carries dreaming (and signal) jobs
        // this encode drainer never processes. A GLOBAL await_drain would block on
        // them, and dreaming jobs enqueued on recall would hang every subsequent
        // capture's encode barrier. The claim (drain_for_stream) and the barrier
        // must scope to the SAME stream.
        queue
            .await_drain_for_stream(
                &encode_stream_id(),
                Duration::from_millis(20),
                Duration::from_secs(30),
            )
            .map_err(|e| {
                crate::content_engine_queue::drain_await_error(e, "await_ingest_drain latch")
            })?;
        // Publish vectors from successful ingests before the barrier returns so
        // those writes are searchable; blocked jobs need not have been ingested.
        self.publish_vector_index()
    }
}
