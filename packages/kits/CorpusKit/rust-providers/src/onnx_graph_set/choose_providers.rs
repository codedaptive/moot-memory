//! `OnnxGraphSet::choose_providers`.

use corpus_kit::encoder::{ComputePlacement, EncoderError, PlacementUnit};

use super::providers_for::providers_for;
use super::{noted_if_waiting, Loaded, OnnxGraphSet, ProbeLoad};

impl OnnxGraphSet {
    /// Try the platform's providers for `unit` on the smallest graph, first
    /// to last (`providers_for`), and keep the first list a session accepts;
    /// the CPU provider alone is the last resort. A list off the requested
    /// unit is reported as the fallback with the first refusal, or, when none
    /// refused, with the fact that the platform tries that provider first
    /// (Linux lists CUDA ahead of OpenVINO) or has no provider for the unit.
    /// Under the `Wait` rule an engine plan the engine refused ends the walk
    /// with that `EngineRefused` (and is noted process-wide,
    /// `process_policy::note_engine_refusal`); a list that cannot be created
    /// (a provider absent from the build) is no refusal and the walk goes on.
    /// After a refusal in this process a GPU list is refused the same way
    /// (`process_policy::GPU_LOAD_BARRED`). Each creation is one bounded load
    /// (`OnnxCallGate::load`; under a fall-back `fall_back_load`, whose overrun
    /// also marks the set dead): an overrun ends the walk at once with its
    /// `DeadlineExceeded`, no later list and no CPU tried. A fall-back load on
    /// a set already dead (a concurrent run overran) is `ModelDead`, with no
    /// ONNX call, and ends the walk the same way.
    pub(super) fn choose_providers(&self, unit: PlacementUnit, load: ProbeLoad<'_>) -> Result<Loaded, EncoderError> {
        let probe = self.ladder.smallest();
        let mut refusal: Option<String> = None;
        let absent = || format!("no {} provider in this build", unit.as_str());
        for (providers, placement) in providers_for(unit, &self.cache_dir) {
            if self.gpu_barred(&placement) {
                return Err(EncoderError::EngineRefused(model_runtime_kit::process_policy::GPU_LOAD_BARRED.into()));
            }
            let started = std::time::Instant::now();
            let created = match self.load_probe(load, placement.unit, &providers)? {
                Ok(session) => match self.engine_checked(probe, &placement, session, started) {
                    Ok(session) => Ok(session),
                    Err(refused) if noted_if_waiting(self.refusal_rule) => return Err(refused),
                    Err(refused) => Err(refused.to_string()),
                },
                // Core ML failing to build the engine's plan while another process holds the engine is a refusal too.
                Err(error) if placement.unit == PlacementUnit::NeuralEngine
                    && model_runtime_kit::process_policy::is_coreml_contention(&error)
                    && noted_if_waiting(self.refusal_rule) => return Err(EncoderError::EngineRefused(error)),
                Err(error) => Err(error),
            };
            match created {
                Ok(session) => {
                    let placement = if placement.unit == unit {
                        placement
                    } else {
                        let reason = refusal.unwrap_or_else(|| {
                            format!("{} is this platform's first provider for a {} request", placement.provider, unit.as_str())
                        });
                        ComputePlacement::fallback(placement.unit, placement.provider, reason)
                    };
                    return Ok(Loaded { providers, placement, session });
                }
                Err(error) => refusal.get_or_insert(error),
            };
        }
        let cpu = vec![ort::execution_providers::CPUExecutionProvider::default().build()];
        let session = self.load_probe(load, PlacementUnit::Cpu, &cpu)?.map_err(EncoderError::LoadFailed)?;
        let placement = match refusal {
            Some(reason) => ComputePlacement::fallback(PlacementUnit::Cpu, "cpu", reason),
            None if unit == PlacementUnit::Cpu => ComputePlacement::on(PlacementUnit::Cpu, "cpu"),
            None => ComputePlacement::fallback(PlacementUnit::Cpu, "cpu", absent()),
        };
        Ok(Loaded { providers: cpu, placement, session })
    }
}
