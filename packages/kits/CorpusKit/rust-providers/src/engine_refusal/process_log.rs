//! The live read of this process's log: the canary, the `/usr/bin/log` read
//! (unix) or the always-failing read (elsewhere), and the logging-off check.

use std::time::Instant;

#[cfg(unix)]
use super::run_bounded::{log_read_error, run_bounded};
#[cfg(unix)]
use super::LOG_READ_SECONDS;

#[cfg(unix)]
extern "C" {
    /// `syslog(3)`: on macOS it writes to the unified log under this process.
    fn syslog(priority: std::os::raw::c_int, format: *const std::os::raw::c_char, ...);
}

/// A token no earlier read wrote: the process id, the clock and a counter.
fn canary_token() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("mootx01-engine-canary-{}-{nanos}-{count}", std::process::id())
}

/// This process's `com.apple.coreml` log over the seconds since `started`
/// (plus two, so a line stamped as the compile began is never missed), read
/// only once the canary written just before it comes back.
pub(super) fn process_log(started: Instant) -> Result<Vec<String>, String> {
    if logging_switched_off(std::env::var("OS_ACTIVITY_MODE").ok().as_deref()) {
        return Err("OS_ACTIVITY_MODE switches the process log off".into());
    }
    read_with_canary(started)
}

/// The read itself: the canary, then the lines; a missing canary is an error.
/// On unix other than macOS `syslog(3)` still writes, but `/usr/bin/log` is
/// absent, so the spawn fails and the read is an error.
#[cfg(unix)]
pub(super) fn read_with_canary(started: Instant) -> Result<Vec<String>, String> {
    read_with_canary_within(started, std::time::Duration::from_secs(LOG_READ_SECONDS))
}

/// The read with the canary, where `/usr/bin/log` may run for at most `window`:
/// production passes `LOG_READ_SECONDS`; the live test passes a wider window so
/// that only a missing canary or a failed `log` fails it.
#[cfg(unix)]
pub(super) fn read_with_canary_within(started: Instant, window: std::time::Duration) -> Result<Vec<String>, String> {
    let token = canary_token();
    let line = std::ffi::CString::new(token.clone()).map_err(|e| e.to_string())?;
    // SAFETY: a constant "%s" format with one NUL-terminated string argument.
    unsafe { syslog(5 /* LOG_NOTICE */, c"%s".as_ptr(), line.as_ptr()) };
    let seconds = started.elapsed().as_secs() + 2;
    let predicate = format!("processID == {} AND (subsystem == \"com.apple.coreml\" OR eventMessage CONTAINS \"{token}\")",
        std::process::id());
    let mut cmd = std::process::Command::new("/usr/bin/log");
    cmd.args(["show", "--style", "compact", "--info", "--last", &format!("{seconds}s"), "--predicate", &predicate]);
    let (status, bytes) = run_bounded(cmd, window).map_err(|failure| log_read_error(failure, window))?;
    if !status.success() {
        return Err(format!("/usr/bin/log exited {status}"));
    }
    parse_log_output(&bytes, &token)
}

/// The lines of a `log show` output, without the canary line: an error when
/// no line holds `token`, since a log that does not return the canary written
/// just before the read is unreadable.
#[cfg(unix)]
pub(super) fn parse_log_output(bytes: &[u8], token: &str) -> Result<Vec<String>, String> {
    let lines: Vec<String> = String::from_utf8_lossy(bytes).lines().map(str::to_string).collect();
    if !lines.iter().any(|line| line.contains(token)) {
        return Err("the canary written to the process log did not read back".into());
    }
    Ok(lines.into_iter().filter(|line| !line.contains(token)).collect())
}

/// The read where there is no unified log (not unix): the canary is written
/// to stderr, which no reader reads back, so the read is always an error and
/// the caller counts it as a refusal.
#[cfg(not(unix))]
pub(super) fn read_with_canary(_started: Instant) -> Result<Vec<String>, String> {
    let token = canary_token();
    eprintln!("engine_refusal: canary {token} (no unified log on this platform; the log reads as unreadable)");
    Err("this platform has no unified log, so the canary cannot read back".into())
}

/// Whether `OS_ACTIVITY_MODE` switches logging off (`disable` or `off`, any
/// case, as measured); a fast path only, the canary decides.
pub(super) fn logging_switched_off(mode: Option<&str>) -> bool {
    mode.is_some_and(|value| value.eq_ignore_ascii_case("disable") || value.eq_ignore_ascii_case("off"))
}
