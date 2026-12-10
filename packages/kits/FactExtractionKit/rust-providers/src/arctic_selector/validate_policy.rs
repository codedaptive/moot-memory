//! The standalone manifest's optional policy check.
/// The optional manifest policy: a threshold in (0, 1), a top-k of at least 1.
pub(super) fn validate_policy(threshold: Option<f64>, top_k: Option<usize>) -> Result<(), String> {
    if threshold.is_some_and(|t| !(t.is_finite() && t > 0.0 && t < 1.0)) || top_k == Some(0) {
        return Err("selector threshold or top_k out of range".into());
    }
    Ok(())
}
