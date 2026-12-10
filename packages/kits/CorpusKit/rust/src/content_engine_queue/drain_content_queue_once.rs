// drain_content_queue_once.rs: `CorpusContentEngine::drain_content_queue_once`, one
// explicit drain pass of the mounted encode queue.

use super::*;

impl CorpusContentEngine {
    /// fire `on_encoded` with the affected content IDs and each drain unit's
    /// encode-end instant, read once from the drain clock after the unit's batch
    /// commits. Returns the count.
    pub fn drain_content_queue_once(&self) -> CorpusKitResult<usize> {
        let (queue, terminal_completions) = {
            let guard = self.queue_state().lock().map_err(|_| {
                CorpusKitError::StoreUnavailable("content queue lock poisoned".into())
            })?;
            match guard.as_ref() {
                Some(s) => (Arc::clone(&s.queue), Arc::clone(&s.terminal_completions)),
                None => return Ok(0),
            }
        };
        let pass = self.drain_content_pass(&queue, &terminal_completions)?;
        Ok(pass.claimed - pass.deferred_busy)
    }
}
