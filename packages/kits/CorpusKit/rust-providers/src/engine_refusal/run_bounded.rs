//! `run_bounded`: a child process bounded by a window, and its error text.

use std::time::Instant;

/// The reader's error text for a bounded `/usr/bin/log` run that gave no output.
#[cfg(unix)]
pub(super) fn log_read_error(failure: Bounded, window: std::time::Duration) -> String {
    match failure {
        Bounded::Spawn(e) | Bounded::Io(e) => format!("/usr/bin/log: {e}"),
        Bounded::TimedOut => format!("/usr/bin/log did not finish within {} s", window.as_secs()),
    }
}

/// Why a bounded child gave no output: it could not start, it was still
/// running when its window closed (it is then killed), or its output or
/// status could not be read.
#[cfg(unix)]
#[derive(Debug)]
pub(super) enum Bounded {
    Spawn(String),
    TimedOut,
    Io(String),
}

/// Run `cmd` with stdout captured and stderr discarded, for at most `window`:
/// the exit status and everything the child wrote to stdout, or why not.
#[cfg(unix)]
pub(super) fn run_bounded(mut cmd: std::process::Command, window: std::time::Duration) -> Result<(std::process::ExitStatus, Vec<u8>), Bounded> {
    use std::time::Duration;
    let mut child = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| Bounded::Spawn(e.to_string()))?;
    // The output is read on its own thread so a full pipe cannot stall the child past the deadline.
    let mut stdout = child.stdout.take().ok_or_else(|| Bounded::Io("no stdout".into()))?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut stdout, &mut bytes).map(|_| bytes)
    });
    let deadline = Instant::now() + window;
    let status = loop {
        match child.try_wait().map_err(|e| Bounded::Io(e.to_string()))? {
            Some(status) => break status,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Bounded::TimedOut);
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let bytes = reader.join().map_err(|_| Bounded::Io("the reader failed".into()))?.map_err(|e| Bounded::Io(e.to_string()))?;
    Ok((status, bytes))
}
