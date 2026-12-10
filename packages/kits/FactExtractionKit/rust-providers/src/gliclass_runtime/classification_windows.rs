//! The classification windows of a prompt, at the ModernBERT source marker.
use super::classification_windows_for;
use super::token_ids::TEXT_TOKEN_ID;
use model_runtime_kit::RuntimeFailure;

/// Keep the exact encoded label prefix and model suffix in every window. The
/// text is encoded once, so windows never split UTF-8 or retokenize a normalized
/// fragment differently. Max pooling expresses multi-label evidence anywhere
/// in the complete source, without dilution by unrelated windows. Uses the
/// ModernBERT source marker; `limit` is the caller's window length.
pub fn classification_windows(ids:&[u32],special:&[u32],limit:usize)
    ->Result<Vec<Vec<u32>>,RuntimeFailure> {
    classification_windows_for(ids,special,limit,TEXT_TOKEN_ID)
}
