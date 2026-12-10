// content_drain_pass.rs: the drain worker's one pass and its bookkeeping:
// the busy backoff, the pending resident-index publish and what the loop does
// next.
//
// Tests: the content_engine_queue::tests unit test
// the_drain_worker_backs_off_and_indexes_once_the_store_clears.

use super::*;

/// One drain pass and its bookkeeping. It never releases `engine` or
/// `queue`: the loop does, in its one fixed order.
pub(super) fn content_drain_pass(
    engine: &CorpusContentEngine,
    queue: &ContentQueue,
    terminal_completions: &ContentTerminalCompletions,
    pending_publish: &mut bool,
    busy_backoff: &mut Option<Duration>,
) -> ContentPassEnd {
    match engine.drain_content_pass(queue, terminal_completions) {
        Ok(pass) if pass.deferred_busy > 0 => {
            // Some jobs went back to pending because the store was busy.
            // Anything else the pass indexed still needs its publish.
            if pass.claimed > pass.deferred_busy {
                *pending_publish = true;
            }
            let pause = next_busy_backoff(*busy_backoff);
            *busy_backoff = Some(pause);
            eprintln!(
                "mootx01 content drain: store busy — {} job(s) left pending, retrying in {} ms",
                pass.deferred_busy,
                pause.as_millis()
            );
            ContentPassEnd::Pause(pause)
        }
        Ok(pass) if pass.claimed > 0 => {
            *busy_backoff = None;
            *pending_publish = true;
            ContentPassEnd::Spin
        }
        Ok(_) => {
            *busy_backoff = None;
            if *pending_publish {
                match engine.publish_vector_index() {
                    Ok(()) => *pending_publish = false,
                    Err(e) => {
                        // Keep the publication pending. The next idle pass
                        // retries instead of silently declaring the burst
                        // published after a transient storage failure.
                        eprintln!("mootx01 content resident-index publish failed: {e:?}");
                    }
                }
            }
            ContentPassEnd::Idle
        }
        Err(e) if e.is_store_busy() => {
            // The pass released its claimed jobs; wait out the lock.
            let pause = next_busy_backoff(*busy_backoff);
            *busy_backoff = Some(pause);
            eprintln!(
                "mootx01 content drain: store busy — {e:?}; jobs left pending, retrying in {} ms",
                pause.as_millis()
            );
            ContentPassEnd::Pause(pause)
        }
        Err(e) => {
            *busy_backoff = None;
            eprintln!("mootx01 content drain loop error: {e:?}");
            ContentPassEnd::Idle
        }
    }
}
