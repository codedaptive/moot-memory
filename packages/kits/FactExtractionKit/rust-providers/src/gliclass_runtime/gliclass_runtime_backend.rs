//! `GliclassRuntimeBackend`: GLiClass classification over a window scorer.
use super::token_ids::{LABEL_TOKEN_ID, TEXT_TOKEN_ID};
use super::{GliclassRuntimeShape, GliclassWindowScorer};
use tokenizers::Tokenizer;

/// GLiClass classification over a window scorer. Refusals match the Swift
/// runtime: label count or limit out of range and text over 128 KiB are
/// `ResourceDenied`; a reserved marker is `ReservedMarker`. Each window's logit
/// becomes `sigmoid(logit / temperature)` and each label keeps its maximum over
/// windows. Rust also checks cancellation and the deadline around every
/// window; Swift leaves both to the manager and task cancellation.
pub struct GliclassRuntimeBackend {
    pub(super) scorer: Option<Box<dyn GliclassWindowScorer>>,
    pub(super) tokenizer: Tokenizer,
    pub(super) shape: GliclassRuntimeShape,
    pub(super) class_token_id:u32,pub(super) text_token_id:u32,
}

impl GliclassRuntimeBackend {
    /// A backend over `scorer` for a ModernBERT GLiClass tokenizer (class token
    /// 50368, source marker 50369), windowed at the shape's sequence length.
    pub fn with_scorer(tokenizer: Tokenizer, shape: GliclassRuntimeShape, scorer: Box<dyn GliclassWindowScorer>) -> Self {
        Self {
            scorer: Some(scorer),
            tokenizer,
            shape,
            class_token_id: LABEL_TOKEN_ID,
            text_token_id: TEXT_TOKEN_ID,
        }
    }
}
