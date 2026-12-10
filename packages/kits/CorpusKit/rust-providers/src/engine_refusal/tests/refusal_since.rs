//! The log decides: the marker, the scripted log, the live read's canary, its
//! bound and the logging-off check.

use super::*;

#[test]
fn the_marker_is_core_mls_own_words() {
    let refused = vec!["[com.apple.coreml:coreml] Hardware fall back after plan build failure.".to_string()];
    assert!(refusal_in(&refused).is_some());
    assert!(refusal_in(&["[com.apple.coreml:coreml] <private> class has successfully loaded the model at <private>.".into()]).is_none());
}

/// A scripted refusal is seen; a scripted clean log is not; an unreadable log is a refusal.
#[test]
fn the_scripted_log_decides() {
    let start = Instant::now();
    let refused = with_log_reader(Box::new(|_| Ok(vec!["Hardware fall back after plan build failure.".into()])), || refusal_since(start));
    assert!(refused.is_some());
    assert_eq!(with_log_reader(Box::new(|_| Ok(vec![])), || refusal_since(start)), None);
    let unreadable = with_log_reader(Box::new(|_| Err("no log".into())), || refusal_since(start)).unwrap();
    assert!(unreadable.contains("could not be read"));
}

/// Where there is no unified log the real reader is unreadable and the
/// check is a refusal, never a clean compile.
#[cfg(not(unix))]
#[test]
fn no_unified_log_is_a_refusal() {
    assert!(read_with_canary(Instant::now()).is_err());
    assert!(refusal_since(Instant::now()).is_some_and(|why| why.contains("could not be read")));
}

/// Logging switched off reads empty, which must not pass for a clean
/// compile: the values that switch it off are refused at once.
#[test]
fn a_switched_off_log_is_a_refusal() {
    for off in ["disable", "DISABLE", "off", "Off"] { assert!(logging_switched_off(Some(off)), "{off}"); }
    assert!(!logging_switched_off(None) && !logging_switched_off(Some("default")));
}

/// A child still running when its window closes times out, is killed and
/// reaped, and the reader reports it with the production text.
#[cfg(unix)]
#[test]
fn a_bounded_child_that_outlives_its_window_times_out() {
    // A sleep length unique to this process, so the check below finds only this child.
    let seconds = format!("60.{}", std::process::id());
    let mut cmd = std::process::Command::new("/bin/sleep");
    cmd.arg(&seconds);
    let failure = run_bounded(cmd, std::time::Duration::from_millis(10)).unwrap_err();
    // A spawn failure is a different result, not a timeout.
    assert!(matches!(failure, Bounded::TimedOut), "{failure:?}");
    // Killed and reaped: no process runs that sleep any more.
    let left = std::process::Command::new("/usr/bin/pgrep").args(["-f", &format!("/bin/sleep {seconds}")])
        .stdout(std::process::Stdio::null()).status().unwrap();
    assert!(!left.success(), "the timed-out child `sleep {seconds}` is still running");
    assert_eq!(log_read_error(failure, std::time::Duration::from_secs(LOG_READ_SECONDS)),
        format!("/usr/bin/log did not finish within {LOG_READ_SECONDS} s"));
}

#[cfg(unix)]
#[test]
fn a_canary_and_fallback_line_return_the_refusal_without_the_canary() {
    let lines = parse_log_output(
        b"notice mootx01-engine-canary-123-456-0\n[com.apple.coreml:coreml] Hardware fall back after plan build failure.\n",
        "mootx01-engine-canary-123-456-0",
    ).unwrap();
    assert_eq!(lines, ["[com.apple.coreml:coreml] Hardware fall back after plan build failure."]);
    assert!(refusal_in(&lines).is_some());
}

#[cfg(unix)]
#[test]
fn a_canary_and_clean_lines_return_no_refusal() {
    let lines = parse_log_output(
        b"notice mootx01-engine-canary-123-456-0\n[com.apple.coreml:coreml] model loaded\n",
        "mootx01-engine-canary-123-456-0",
    ).unwrap();
    assert_eq!(lines, ["[com.apple.coreml:coreml] model loaded"]);
    assert_eq!(refusal_in(&lines), None);
}

#[cfg(unix)]
#[test]
fn a_log_without_the_canary_is_unreadable() {
    let error = parse_log_output(
        b"[com.apple.coreml:coreml] model loaded\n",
        "mootx01-engine-canary-123-456-0",
    ).unwrap_err();
    assert!(error.contains("did not read back"), "{error}");
}
