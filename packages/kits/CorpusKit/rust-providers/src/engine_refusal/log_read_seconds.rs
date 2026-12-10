//! `LOG_READ_SECONDS`.

/// The longest a log read may take (measured: under a second); a read still
/// running then is killed and counts as a refusal.
pub const LOG_READ_SECONDS: u64 = 10;
