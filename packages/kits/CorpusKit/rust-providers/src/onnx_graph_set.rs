//! One ONNX asset: the fixed-shape graphs of an artifact, their shared
//! weights, one ONNX Runtime session per shape created on first use and
//! kept, and where the sessions run (RUST_ONNX_ENCODER_SPEC Part 2, items
//! 3, 4 and 6). Both encoder seams are built on it.
//!
//! Execution providers, in order, then the CPU provider:
//! - macOS: Core ML with `ModelFormat=MLProgram`,
//!   `MLComputeUnits=CPUAndNeuralEngine`, `RequireStaticInputShapes=1` and a
//!   model cache directory; then Core ML with `CPUAndGPU`. With all units
//!   allowed Core ML places these graphs on the GPU (measured: a 16×128
//!   Arctic batch 56 ms on the GPU against 49 ms on the engine). Encoders stay
//!   on the engine, so the engine list comes first and `All` is never requested.
//! - Windows: QNN on Snapdragon, OpenVINO on Intel, DirectML otherwise.
//! - Linux: CUDA, OpenVINO or MIGraphX where present.
//!
//! The requested unit (the estate's `encoder.compute_unit` or
//! `encoder.bulk_compute_unit`, `neural-engine` by default) drops every list
//! for an earlier unit of neural-engine, gpu, cpu (`providers_for`), so a
//! GPU request never registers the engine and a CPU request registers only
//! the CPU provider. The reported placement is the load path: the unit of
//! the list a session accepted, and, when that is not the requested unit,
//! the requested unit's refusal (or the absence of a provider for it) as the
//! fallback reason. A stack sample of the serving process is the
//! proof of where a graph ran. There is no fallback to another runtime: a
//! session that cannot be created on any provider is a load failure.
//!
//! The Neural Engine rule: Core ML answers an engine without
//! resources by building the plan for another unit, with no error, and the
//! session still reports the engine. Every session the engine list creates is
//! checked against this process's log (`engine_refusal`); a refused one is
//! dropped, its compiled entry removed, and never used: at load the next list
//! is tried and reported as the fallback with the refusal as its reason; for a
//! later shape the set moves to the fallback the same way (its engine sessions
//! dropped) and the run goes on there. A set that asked for the engine and is
//! on a fallback re-attempts the engine before a run, at most once every
//! `REATTEMPT_SECONDS`. It makes one try per engine provider list; the Swift
//! encoders retry a transient refusal up to their policy's tries.
//!
//! The bound and the dead mark (`OnnxCallGate`, `OnnxCallBounds`): every
//! session creation and every `session.run` is a bounded call on its own
//! helper thread, and the set's state lock is never held across one. A load
//! attempt that overruns ends the load with `DeadlineExceeded` (a re-attempt's
//! overrun ends re-attempts for good and the set stays where it is); a run or
//! a shape's first session that overruns, a run's runtime error, and a
//! fall-back load that overruns mark the set dead, and every later run is
//! `ModelDead` at once, with no ONNX call: dead is final for the set. A
//! re-attempt load that meets the set dead, or finishes after a concurrent
//! death, installs nothing and leaves the placement as it is. A stuck
//! call keeps its helper thread, its inputs, the session (and its device
//! memory) and that session's mutex; nothing reclaims them.

use std::path::PathBuf;
use std::sync::Mutex;

use corpus_kit::encoder::PlacementUnit;

use model_runtime_kit::process_policy::EngineRefusalRule;
use crate::onnx_call_bounds::OnnxCallBounds;
use crate::onnx_call_gate::OnnxCallGate;
use crate::onnx_session_maker::OnnxSessionMaker;
use crate::shape_ladder::ShapeLadder;

// The set's own pieces, each in its file beside this one; as child modules they
// read the set's private fields without widening them.
#[path = "onnx_graph_set_creation_text.rs"]
mod creation_text;
#[path = "onnx_graph_set_install.rs"]
mod install;
#[path = "onnx_graph_set_load_probe.rs"]
mod load_probe;
#[path = "onnx_graph_set_loaded.rs"]
mod loaded;
#[path = "onnx_graph_set_lock.rs"]
mod lock;
#[path = "onnx_graph_set_probe_load.rs"]
mod probe_load;
#[path = "onnx_graph_set_reattempt_lists.rs"]
mod reattempt_lists;
#[path = "onnx_graph_set_reattempt_start.rs"]
mod reattempt_start;
#[path = "onnx_graph_set_session.rs"]
mod session;
#[cfg(feature = "test-seams")]
#[path = "onnx_graph_set_test_seams.rs"]
mod test_seams;
use creation_text::creation_text;
use loaded::Loaded;
use probe_load::ProbeLoad;
use engine_rule::noted_if_waiting;
use graph_state::GraphState;

// The set's later pieces, in `onnx_graph_set/`.
mod accessors;
mod choose_providers;
mod default_cache_dir;
mod engine_checked;
mod engine_rule;
mod fall_back;
mod graph_state;
mod open;
mod providers_for;
mod read_f16_output;
mod reattempt_engine;
mod reattempt_seconds;
mod run;
pub use default_cache_dir::default_cache_dir;
pub use read_f16_output::read_f16_output;
pub use reattempt_seconds::REATTEMPT_SECONDS;

/// The graphs of one artifact in one directory.
pub struct OnnxGraphSet {
    /// The graph directory, the artifact and the sessions' intra-op thread
    /// count (`process_policy::onnx_intra_op_threads` when the set opened).
    maker: OnnxSessionMaker,
    ladder: ShapeLadder,
    /// The unit the caller asked for.
    requested: PlacementUnit,
    /// Where Core ML keeps compiled graphs (a refused one is removed there).
    cache_dir: PathBuf,
    /// The process's engine refusal rule when the set opened
    /// (`process_policy::engine_refusal_rule`).
    refusal_rule: EngineRefusalRule,
    /// The set's bounded calls and its dead mark.
    gate: OnnxCallGate,
    /// The set's bounds: a lookup that meets a fall-back waits at most `lookup`.
    bounds: OnnxCallBounds,
    state: Mutex<GraphState>,
}

#[cfg(test)]
mod engine_rule_tests;
