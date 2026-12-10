//! `OnnxGraphSet::open` and `OnnxGraphSet::open_with`.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use corpus_kit::encoder::{ComputePlacement, EncoderError, PlacementUnit};
use model_runtime_kit::process_policy::EngineRefusalRule;

use crate::fall_back_watch::FallBackWatch;
use crate::onnx_call_bounds::OnnxCallBounds;
use crate::onnx_call_gate::OnnxCallGate;
use crate::onnx_session_maker::OnnxSessionMaker;
use crate::shape_ladder::ShapeLadder;

use super::{GraphState, OnnxGraphSet, ProbeLoad};

impl OnnxGraphSet {
    /// Open the artifact `artifact` under `directory`
    /// (`<directory>/<artifact>-r<rows>_l<length>.onnx` per shape and
    /// `<artifact>.weights`), read its shape ladder from the file names,
    /// initialize ONNX Runtime through the process owner, and create the
    /// smallest shape's session so a bad asset fails at load, not at the
    /// first search. `model_id` is the name the bound's and the dead mark's
    /// errors give the model; `cache_dir` is where Core ML keeps its compiled
    /// models; `unit` is the requested compute unit (see `providers_for`). The
    /// process's engine refusal rule and thread count (`process_policy`) hold
    /// for the set's life, and its calls are bounded by `OnnxCallBounds::live`.
    pub fn open(directory: &Path, artifact: &str, model_id: &str, cache_dir: &Path, unit: PlacementUnit)
        -> Result<Self, EncoderError> {
        Self::open_with(directory, artifact, model_id, cache_dir, unit, model_runtime_kit::process_policy::engine_refusal_rule(),
            model_runtime_kit::process_policy::onnx_intra_op_threads(), OnnxCallBounds::live())
    }

    /// `open` under an explicit rule, thread count and bounds (the tests'
    /// seam, so no test sets the process-wide rule other tests' sets read).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open_with(directory: &Path, artifact: &str, model_id: &str, cache_dir: &Path, unit: PlacementUnit,
                 refusal_rule: EngineRefusalRule, intra_threads: usize, bounds: OnnxCallBounds) -> Result<Self, EncoderError> {
        let entries = std::fs::read_dir(directory)
            .map_err(|e| EncoderError::ModelUnavailable(format!("{}: {e}", directory.display())))?;
        let names: Vec<String> = entries
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect();
        let ladder = ShapeLadder::from_graph_file_names(artifact, names.iter().map(String::as_str))
            .map_err(|_| EncoderError::ModelUnavailable(format!("{}: no {artifact}-r<rows>_l<length>.onnx graph", directory.display())))?;
        let weights = directory.join(format!("{artifact}.weights"));
        if !weights.is_file() {
            return Err(EncoderError::ModelUnavailable(format!("{}: missing", weights.display())));
        }
        onnx_runtime_lib::initialize(None).map_err(|e| EncoderError::ModelUnavailable(e.to_string()))?;
        let set = Self {
            maker: OnnxSessionMaker::new(directory.to_path_buf(), artifact.to_string(), intra_threads.max(1)),
            ladder,
            requested: unit,
            cache_dir: cache_dir.to_path_buf(),
            refusal_rule,
            gate: OnnxCallGate::new(model_id.to_string(), bounds.clone()),
            bounds,
            state: Mutex::new(GraphState { placement: ComputePlacement::on(PlacementUnit::Cpu, "cpu"),
                providers: Vec::new(), sessions: HashMap::new(), last_reattempt: None, generation: 0,
                fall_back: FallBackWatch::default() }),
        };
        let loaded = set.choose_providers(unit, ProbeLoad::First(&set.bounds))?;
        set.install(&mut set.lock(), loaded);
        Ok(set)
    }
}
