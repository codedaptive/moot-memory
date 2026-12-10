//! What a probe-session load hands back to `OnnxGraphSet`.

use corpus_kit::encoder::ComputePlacement;
use ort::execution_providers::ExecutionProviderDispatch;
use ort::session::Session;

/// A provider list a probe session accepted, with that session.
pub(super) struct Loaded {
    pub(super) providers: Vec<ExecutionProviderDispatch>,
    pub(super) placement: ComputePlacement,
    pub(super) session: Session,
}
