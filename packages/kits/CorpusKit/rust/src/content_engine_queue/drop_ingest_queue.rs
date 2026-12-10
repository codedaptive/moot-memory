// drop_ingest_queue.rs: `CorpusContentEngine::drop_ingest_queue`, the queue and
// drain-worker teardown.

use super::*;

impl CorpusContentEngine {
    /// Tear down the queue and drain worker (set stop, join unless called on
    /// the worker itself). Idempotent.
    pub fn drop_ingest_queue(&self) {
        let taken = {
            let mut guard = match self.queue_state().lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            guard.take()
        };
        if let Some(mut state) = taken {
            state.stop.store(true, Ordering::SeqCst);
            if let Some(worker) = state.worker.take() {
                join_unless_current(worker);
            }
        }
    }
}
