// drop_ingest_queue.rs: `Corpus::drop_ingest_queue`, the ingest queue and drain-worker teardown.

use super::*;

impl Corpus {
    /// Tear down the corpus's ingest queue and stop its drain workers.
    /// Idempotent. Sets the stop flag, then joins each worker (it observes the
    /// flag on its next pass and exits) before returning, so a host that needs
    /// the estate file closed calls this. Run by `Drop` on the worker itself
    /// (a mid-pass release), it cannot join that worker; the worker releases
    /// the queue when its pass ends.
    pub fn drop_ingest_queue(&self) {
        let taken = {
            let mut guard = match self.ingest_queue.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            guard.take()
        };
        if let Some(mut state) = taken {
            state.stop.store(true, Ordering::SeqCst);
            if let Some(worker) = state.worker.take() {
                crate::content_engine_queue::join_unless_current(worker);
            }
            if let Some(worker) = state.worker_import.take() {
                crate::content_engine_queue::join_unless_current(worker);
            }
        }
    }
}
