// sleep_unless_stopped.rs: `sleep_unless_stopped`, a sleep that wakes early on stop.

use super::*;

/// Sleep `total`, waking early when `stop` is set so neither a busy-store
/// backoff nor a lease-standby wait delays `drop_ingest_queue`'s join by more
/// than one slice. Shared with the Corpus ingest and import drain loops.
pub(crate) fn sleep_unless_stopped(stop: &AtomicBool, total: Duration) {
    // 25 ms slices: finer than the shortest backoff, coarse enough that the
    // flag check costs nothing.
    const SLICE: Duration = Duration::from_millis(25);
    let mut remaining = total;
    while !remaining.is_zero() && !stop.load(Ordering::SeqCst) {
        let step = remaining.min(SLICE);
        std::thread::sleep(step);
        remaining -= step;
    }
}
