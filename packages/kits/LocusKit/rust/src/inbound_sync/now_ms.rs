/// Wall-clock milliseconds for the seam's re-grade stamps: an inbound apply
/// carries no caller time.
pub(super) fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
