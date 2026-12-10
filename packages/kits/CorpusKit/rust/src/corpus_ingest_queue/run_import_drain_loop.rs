// run_import_drain_loop.rs: `run_import_drain_loop`, the import drain worker's loop.

use super::*;

/// The IMPORT poll drain loop body — the discrete bulk-import twin of
/// `run_ingest_drain_loop`. Same shape: lease-guarded single drainer,
/// crash-recovery reclaim on every entry into holding (including peer takeover),
/// bounded spin-drain passes, and an idle poll cadence. Differences: claims the
/// `"import"` stream, ingests via `ingest_batch_import` (chunk + BM25 — no embed),
/// and has NO vector-index publish step (the import drain writes no vectors;
/// the import cycle's tail `Corpus::reindex` embeds + publishes once). A crash
/// mid-import leaves durable "cur" rows; the next entry into holding reclaims
/// them to "new" so the import resumes where it died. It holds the queue weakly
/// and releases it before the corpus, as the encode loop does.
pub(super) fn run_import_drain_loop(
    corpus: Weak<Corpus>,
    queue: Weak<IngestQueue>,
    stop: Arc<AtomicBool>,
    lease: Option<DrainLease>,
    #[cfg(test)] standby_trace: Arc<StandbyTrace>,
) {
    let mut held_lease_at: Option<f64> = None;
    while !stop.load(Ordering::SeqCst) {
        if let Some(lease) = &lease {
            let now = wall_now_secs();
            let refresh_due = held_lease_at
                .map(|t| now - t >= DRAIN_LEASE_HEARTBEAT_SECS)
                .unwrap_or(true);
            if refresh_due {
                let entering = entered_holding(held_lease_at, now);
                if lease.try_acquire(now) {
                    held_lease_at = Some(now);
                    if entering {
                        // Held for this call only, before any corpus upgrade.
                        let Some(reclaim_queue) = queue.upgrade() else {
                            break;
                        };
                        let reclaimed = reclaim_queue.reclaim_in_flight_for_stream(&import_stream_id());
                        drop(reclaim_queue);
                        match reclaimed {
                            Ok(n) if n > 0 => {
                                eprintln!(
                                    "mootx01 import drain: reclaimed {} orphaned in-flight job(s) — prior import drainer died mid-ingest",
                                    n
                                );
                            }
                            Ok(_) => {}
                            Err(e) => {
                                eprintln!(
                                    "mootx01 import drain: reclaim_in_flight_for_stream failed: {:?}",
                                    e
                                );
                            }
                        }
                    }
                } else {
                    // Another process holds a fresh import lease — warm standby,
                    // woken at once by stop (same wait as the encode worker).
                    held_lease_at = None;
                    #[cfg(test)]
                    standby_trace.record_import();
                    sleep_unless_stopped(&stop, Duration::from_secs(3));
                    continue;
                }
            } else if let Some(held_at) = held_lease_at {
                if now - held_at >= DRAIN_LEASE_HEARTBEAT_SECS {
                    lease.heartbeat(now);
                    held_lease_at = Some(now);
                }
            }
        }
        let Some(corpus) = corpus.upgrade() else {
            break;
        };
        let Some(queue) = queue.upgrade() else {
            break;
        };
        // Errors are non-fatal: the next pass / the import cycle reconciles.
        // A positive pass spin-drains the rest of the burst.
        let spin = matches!(corpus.drain_import_with_queue(&queue), Ok(n) if n > 0);
        drop(queue);
        drop(corpus);
        if !spin {
            std::thread::sleep(Duration::from_millis(15));
        }
    }
    if let Some(lease) = &lease {
        lease.release();
    }
}
