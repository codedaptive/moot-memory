use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use corpus_kit::encoder::{ComputePlacement, EncoderError, PlacementUnit};
use model_runtime_kit::process_policy::EngineRefusalRule;

use super::super::{GraphState, OnnxGraphSet};
use crate::fall_back_watch::FallBackWatch;
use crate::onnx_call_bounds::OnnxCallBounds;
use crate::onnx_call_gate::OnnxCallGate;
use crate::onnx_session_maker::OnnxSessionMaker;
use crate::shape_ladder::ShapeLadder;

fn graph_set() -> OnnxGraphSet {
    let path = PathBuf::from("/nonexistent/corpuskit-reattempt");
    let bounds = OnnxCallBounds::live();
    OnnxGraphSet {
        maker: OnnxSessionMaker::new(path.clone(), "Art".into(), 1),
        ladder: ShapeLadder::from_graph_file_names("Art", ["Art-r1_l32.onnx"]).unwrap(),
        requested: PlacementUnit::NeuralEngine,
        cache_dir: path,
        refusal_rule: EngineRefusalRule::FallBack,
        gate: OnnxCallGate::new("model-r".into(), bounds.clone()),
        bounds,
        state: Mutex::new(GraphState {
            placement: ComputePlacement::fallback(PlacementUnit::Gpu, "coreml", "busy"),
            providers: Vec::new(),
            sessions: HashMap::new(),
            last_reattempt: None,
            generation: 0,
            fall_back: FallBackWatch::default(),
        }),
    }
}

#[test]
fn deadline_contract_dead_due_set_reattempt_is_a_no_op() {
    let set = graph_set();
    set.gate.mark_dead_for_test("prediction did not return within 30.0 seconds");

    assert!(!set.reattempt_start(|| panic!("dead set must not read the clock")));
    assert_eq!(set.state.lock().unwrap().last_reattempt, None);
    set.reattempt_engine();
    assert_eq!(set.state.lock().unwrap().last_reattempt, None);
    assert_eq!(set.placement(), ComputePlacement::fallback(PlacementUnit::Gpu, "coreml", "busy"));
    assert_eq!(set.run(set.ladder.smallest(), Vec::new(), |_| Ok(())),
        Err(EncoderError::ModelDead("model-r: dead since prediction did not return within 30.0 seconds".into())));
}

#[test]
fn deadline_contract_live_due_set_starts_clock() {
    let set = graph_set();

    assert!(set.reattempt_start(|| Duration::from_secs(100)));
    assert_eq!(set.state.lock().unwrap().last_reattempt, Some(Duration::from_secs(100)));
    assert!(!set.reattempt_start(|| Duration::from_secs(130)));
    assert_eq!(set.state.lock().unwrap().last_reattempt, Some(Duration::from_secs(100)));
    assert!(set.reattempt_start(|| Duration::from_secs(160)));
    assert_eq!(set.state.lock().unwrap().last_reattempt, Some(Duration::from_secs(160)));
}

#[test]
fn deadline_contract_reattempt_clock_saturates_when_now_precedes_last() {
    let set = graph_set();
    set.state.lock().unwrap().last_reattempt = Some(Duration::from_secs(100));

    assert!(!set.reattempt_start(|| Duration::from_secs(90)));
    assert_eq!(set.state.lock().unwrap().last_reattempt, Some(Duration::from_secs(100)));
}
