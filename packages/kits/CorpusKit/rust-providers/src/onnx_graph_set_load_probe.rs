//! `OnnxGraphSet::load_probe`.

use corpus_kit::encoder::{EncoderError, PlacementUnit};
use ort::execution_providers::ExecutionProviderDispatch;
use ort::session::Session;

use crate::onnx_call_gate::OnnxCallGate;
use super::{creation_text, OnnxGraphSet, ProbeLoad};

impl OnnxGraphSet {
    /// One bounded probe-session creation on `providers` (a list on `unit`) for `load`.
    pub(super) fn load_probe(&self, load: ProbeLoad<'_>, unit: PlacementUnit, providers: &[ExecutionProviderDispatch])
        -> Result<Result<Session, String>, EncoderError> {
        let creation = self.maker.creation(self.ladder.smallest(), providers);
        creation_text(match load {
            ProbeLoad::First(bounds) => OnnxCallGate::load(self.maker.artifact(), bounds, creation),
            ProbeLoad::FallBack => self.gate.fall_back_load(&format!("load on {}", unit.as_str()), creation),
        })
    }
}
