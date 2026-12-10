// reindex_latch.rs: the module index of the "reindex owed" latch.
//! The "reindex owed" latch. Called at the tail of every migration that invalidates
//! the dense float embedding lane. No boolean argument: the function can only set the
//! latch, never clear it. Clearing happens only after a successful rebuild completes.
//!
//! ## Protocol (REINDEX_REQUIRED_MIGRATION_DESIGN §3.2)
//!
//!   0. Read the manifest flag. If already set, a rebuild is already owed —
//!      return immediately without touching the queue.
//!   1. Check the reindex stream: if a pending ('new') job already exists,
//!      go straight to the bit-set step.
//!   2. Enqueue a reindex marker job (best-effort; errors captured, not
//!      propagated). The marker's HLC stamp is taken first; a refused stamp
//!      is returned before any job is built.
//!   3. Read back once — a return-without-error is not proof of a durable row.
//!   4. Job confirmed: write the durable manifest flag.
//!   5. No job: leave the flag clear, print the deferral line.
//!
//! ## Rules (§3.2)
//!     `pending_count_for_stream` counts only `status = 'new'` rows; once
//!     the drainer claims the job ('new' → 'cur') or the job completes
//!     ('done'), it returns 0 and a naive stream-count guard would fire a
//!     second enqueue. The manifest flag is the durable "rebuild owed" record
//!     and is cleared only by a successful rebuild; checking it first closes
//!     both the claim-window and the completion-window.
//!   * Enqueue first, record after. Flag-without-job is the silent failure.
//!   * Verify by read-back, not by trusting the enqueue return value.
//!   * No retry loop. One attempt, one verification, then out.
//!   * Called at the tail of a sequential migration train. N steps produce
//!     exactly one rebuild. Concurrent callers are outside the documented
//!     contract; window (iii) is not addressed here.
//!   * Cleared only by a successful rebuild — never here.

mod latch_constants;
mod reindex_marker_job;
mod reindex_required;

pub use latch_constants::{REINDEX_MANIFEST_KEY, REINDEX_STREAM_ID};
pub use reindex_required::reindex_required;
