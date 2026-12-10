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

#[derive(Debug, PartialEq, Eq)]
struct Marker;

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
            last_reattempt: Some(Duration::from_secs(42)),
            generation: 7,
            fall_back: FallBackWatch::default(),
        }),
    }
}

fn lists() -> Vec<(u8, ComputePlacement)> {
    vec![
        (1, ComputePlacement::on(PlacementUnit::NeuralEngine, "coreml")),
        (2, ComputePlacement::on(PlacementUnit::NeuralEngine, "other")),
    ]
}

#[test]
fn deadline_contract_reattempt_load_finishing_after_death_installs_nothing() {
    let set = graph_set();
    let mut loads = 0;
    let mut installs = 0;
    set.reattempt_lists(lists(), |_, _| {
        loads += 1;
        set.gate.mark_dead_for_test("prediction threw an error");
        Ok(Ok(Marker))
    }, |_, _, _, _| installs += 1);

    assert_eq!(loads, 1);
    assert_eq!(installs, 0);
    let state = set.state.lock().unwrap();
    assert_eq!(state.placement, ComputePlacement::fallback(PlacementUnit::Gpu, "coreml", "busy"));
    assert_eq!(state.generation, 7);
    assert_eq!(state.last_reattempt, Some(Duration::from_secs(42)));
    assert!(state.sessions.is_empty());
    drop(state);
    assert_eq!(set.run(set.ladder.smallest(), Vec::new(), |_| Ok(())),
        Err(EncoderError::ModelDead("model-r: dead since prediction threw an error".into())));
}

#[test]
fn deadline_contract_reattempt_load_failing_after_death_keeps_reason() {
    let set = graph_set();
    let mut loads = 0;
    let mut installs = 0;
    set.reattempt_lists(lists(), |_, _| {
        loads += 1;
        set.gate.mark_dead_for_test("prediction threw an error");
        Ok(Err("engine said no".into()))
    }, |_, _, _, _: Marker| installs += 1);

    assert_eq!(loads, 1);
    assert_eq!(installs, 0);
    assert_eq!(set.placement(), ComputePlacement::fallback(PlacementUnit::Gpu, "coreml", "busy"));
}

#[test]
fn deadline_contract_reattempt_load_meeting_dead_gate_stops() {
    let set = graph_set();
    let mut loads = 0;
    let mut installs = 0;
    set.reattempt_lists(lists(), |_, _| {
        loads += 1;
        Err(EncoderError::ModelDead("model-r: dead since x".into()))
    }, |_, _, _, _: Marker| installs += 1);

    assert_eq!(loads, 1);
    assert_eq!(installs, 0);
    let state = set.state.lock().unwrap();
    assert_eq!(state.placement, ComputePlacement::fallback(PlacementUnit::Gpu, "coreml", "busy"));
    assert_eq!(state.last_reattempt, Some(Duration::from_secs(42)));
    assert_eq!(state.generation, 7);
    assert!(state.sessions.is_empty());
}

#[test]
fn deadline_contract_live_reattempt_installs_a_clean_session() {
    let set = graph_set();
    let mut loads = 0;
    let mut installed = Vec::new();
    set.reattempt_lists(lists(), |_, _| {
        loads += 1;
        Ok(Ok(Marker))
    }, |_, list, placement, marker| installed.push((list, placement, marker)));

    assert_eq!(loads, 1);
    assert_eq!(installed, vec![(1, ComputePlacement::on(PlacementUnit::NeuralEngine, "coreml"), Marker)]);
}

#[test]
fn deadline_contract_live_reattempt_overrun_ends_the_walk() {
    let set = graph_set();
    let mut loads = 0;
    let mut installs = 0;
    set.reattempt_lists(lists(), |_, _| {
        loads += 1;
        Err(EncoderError::DeadlineExceeded("model-r: load on neural-engine did not return within 180.0 seconds".into()))
    }, |_, _, _, _: Marker| installs += 1);

    assert_eq!(loads, 1);
    assert_eq!(installs, 0);
    assert_eq!(set.placement(), ComputePlacement::fallback(PlacementUnit::Gpu, "coreml",
        "encoder deadline exceeded: model-r: load on neural-engine did not return within 180.0 seconds"));
}

#[test]
fn deadline_contract_live_reattempt_failure_continues_in_order() {
    let set = graph_set();
    let mut loaded = Vec::new();
    let mut installed = Vec::new();
    set.reattempt_lists(lists(), |list, placement| {
        loaded.push((*list, placement.clone()));
        if *list == 1 { Ok(Err("engine said no".into())) } else { Ok(Ok(Marker)) }
    }, |state, list, placement, marker| {
        assert_eq!(state.placement, ComputePlacement::fallback(PlacementUnit::Gpu, "coreml", "engine said no"));
        installed.push((list, placement, marker));
    });

    assert_eq!(loaded, vec![
        (1, ComputePlacement::on(PlacementUnit::NeuralEngine, "coreml")),
        (2, ComputePlacement::on(PlacementUnit::NeuralEngine, "other")),
    ]);
    assert_eq!(installed, vec![(2, ComputePlacement::on(PlacementUnit::NeuralEngine, "other"), Marker)]);
}
