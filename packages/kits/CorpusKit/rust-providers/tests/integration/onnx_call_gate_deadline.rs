//! The gate's bounded calls (`OnnxCallGate`): each runs on its `onnx-call`
//! helper thread while the fake timer waits on its own thread, or on the live
//! `recv_timeout` timer.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use corpus_kit::encoder::EncoderError;
use corpus_kit_providers::OnnxCallBounds;
use corpus_kit_providers::deadline_test_seams::{is_dead_or_overrun, passes_through, OnnxCallGate};
use crate::deadline_contract::{CallCount, Stall, Timer};

#[test]
fn deadline_contract_run_deadline() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = OnnxCallGate::new("model-a".into(), timer.bounds());
    let op = Arc::clone(&stall);
    let caller = thread::spawn(move || gate.run("prediction", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let result = caller.join().unwrap();
    stall.end();
    assert_eq!(result, Err(EncoderError::DeadlineExceeded(
        "model-a: prediction did not return within 30.0 seconds".into())));
    assert_eq!(timer.values(), vec![Duration::from_secs(30)]);
}

#[test]
fn deadline_contract_dead_gate_skips_run_and_timer() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = Arc::new(OnnxCallGate::new("model-b".into(), timer.bounds()));
    let op = Arc::clone(&stall);
    let worker_gate = Arc::clone(&gate);
    let caller = thread::spawn(move || worker_gate.run("prediction", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let first = caller.join().unwrap();
    let calls = Arc::new(CallCount::default());
    let count = Arc::clone(&calls);
    let second = gate.run("next", move || { count.add(); Ok(2) });
    stall.end();
    assert!(matches!(first, Err(EncoderError::DeadlineExceeded(_))));
    assert_eq!(second, Err(EncoderError::ModelDead(
        "model-b: dead since prediction did not return within 30.0 seconds".into())));
    assert_eq!(calls.value(), 0);
    assert_eq!(timer.values(), vec![Duration::from_secs(30)]);
}

#[test]
fn deadline_contract_dead_gate_skips_fall_back_load_and_timer() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = Arc::new(OnnxCallGate::new("model-b".into(), timer.bounds()));
    let op = Arc::clone(&stall);
    let worker_gate = Arc::clone(&gate);
    let caller = thread::spawn(move || worker_gate.run("prediction", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let first = caller.join().unwrap();
    let calls = Arc::new(CallCount::default());
    let count = Arc::clone(&calls);
    let second = gate.fall_back_load("load on gpu", move || { count.add(); Ok(()) });
    stall.end();
    assert!(matches!(first, Err(EncoderError::DeadlineExceeded(_))));
    assert_eq!(second, Err(EncoderError::ModelDead(
        "model-b: dead since prediction did not return within 30.0 seconds".into())));
    assert_eq!(calls.value(), 0);
    assert_eq!(timer.values().len(), 1);
    assert_eq!(timer.values(), vec![Duration::from_secs(30)]);
}

#[test]
fn deadline_contract_dead_gate_skips_reattempt_load_and_timer() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = Arc::new(OnnxCallGate::new("model-b".into(), timer.bounds()));
    let op = Arc::clone(&stall);
    let worker_gate = Arc::clone(&gate);
    let caller = thread::spawn(move || worker_gate.run("prediction", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let first = caller.join().unwrap();
    let calls = Arc::new(CallCount::default());
    let count = Arc::clone(&calls);
    let second = gate.reattempt_load("load on neural-engine", move || { count.add(); Ok(()) });
    stall.end();
    assert!(matches!(first, Err(EncoderError::DeadlineExceeded(_))));
    assert_eq!(second, Err(EncoderError::ModelDead(
        "model-b: dead since prediction did not return within 30.0 seconds".into())));
    assert_eq!(calls.value(), 0);
    assert_eq!(timer.values().len(), 1);
    assert_eq!(timer.values(), vec![Duration::from_secs(30)]);
    assert!(!gate.reattempts_ended());
}

#[test]
fn deadline_contract_runtime_error_kills_model() {
    let timer = Arc::new(Timer::default());
    let gate = OnnxCallGate::new("model-c".into(), timer.bounds());
    let first = gate.run("prediction", || -> Result<i32, _> {
        Err(EncoderError::InferenceFailed("transient KernelError 73".into()))
    });
    timer.end();
    let calls = Arc::new(CallCount::default());
    let count = Arc::clone(&calls);
    let second = gate.run("next", move || { count.add(); Ok(1) });
    assert_eq!(first, Err(EncoderError::InferenceFailed("transient KernelError 73".into())));
    let error = second.unwrap_err();
    assert_eq!(error, EncoderError::ModelDead("model-c: dead since prediction threw an error".into()));
    assert!(is_dead_or_overrun(&error));
    assert!(passes_through(&error));
    assert_eq!(calls.value(), 0);
}

#[test]
fn deadline_contract_lookup_deadline() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = Arc::new(OnnxCallGate::new("model-d".into(), timer.bounds()));
    let op = Arc::clone(&stall);
    let worker_gate = Arc::clone(&gate);
    let caller = thread::spawn(move || worker_gate.lookup("entrypoint 's' lookup", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let result = caller.join().unwrap();
    let dead = gate.dead_reason();
    stall.end();
    assert_eq!(result, Err(EncoderError::DeadlineExceeded(
        "model-d: entrypoint 's' lookup did not return within 45.0 seconds".into())));
    assert_eq!(timer.values(), vec![Duration::from_secs(45)]);
    assert!(dead.is_some());
}

#[test]
fn deadline_contract_lookup_error_leaves_live() {
    let timer = Arc::new(Timer::default());
    let gate = OnnxCallGate::new("model-e".into(), timer.bounds());
    let result = gate.lookup("entrypoint", || -> Result<i32, _> { Err(EncoderError::LoadFailed("marker 91".into())) });
    timer.end();
    assert_eq!(result, Err(EncoderError::LoadFailed("marker 91".into())));
    assert_eq!(gate.dead_reason(), None);
}

#[test]
fn deadline_contract_load_and_reattempt_deadlines() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let bounds = timer.bounds();
    let op = Arc::clone(&stall);
    let caller = thread::spawn(move || OnnxCallGate::load("asset-f", &bounds, move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let first = caller.join().unwrap();
    stall.end();
    assert_eq!(first, Err(EncoderError::DeadlineExceeded("asset-f: load did not return within 180.0 seconds".into())));
    assert_eq!(timer.values(), vec![Duration::from_secs(180)]);

    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = Arc::new(OnnxCallGate::new("model-f".into(), timer.bounds()));
    let worker_gate = Arc::clone(&gate);
    let op = Arc::clone(&stall);
    let caller = thread::spawn(move || worker_gate.reattempt_load("reload", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let retry = caller.join().unwrap();
    stall.end();
    assert_eq!(retry, Err(EncoderError::DeadlineExceeded("model-f: reload did not return within 180.0 seconds".into())));
    assert_eq!(timer.values(), vec![Duration::from_secs(180)]);
    assert!(gate.reattempts_ended());
    assert_eq!(gate.dead_reason(), None);
}

#[test]
fn deadline_contract_fallback_overrun_marks_dead() {
    let timer = Arc::new(Timer::default());
    let stall = Arc::new(Stall::default());
    let gate = Arc::new(OnnxCallGate::new("model-fallback".into(), timer.bounds()));
    let worker_gate = Arc::clone(&gate);
    let op = Arc::clone(&stall);
    let caller = thread::spawn(move || worker_gate.fall_back_load("fallback", move || { op.wait(); Ok(1) }));
    stall.started.wait();
    timer.end();
    let result = caller.join().unwrap();
    stall.end();
    assert_eq!(result, Err(EncoderError::DeadlineExceeded(
        "model-fallback: fallback did not return within 180.0 seconds".into())));
    assert_eq!(gate.dead_reason(), Some("model-fallback: dead since fallback did not return within 180.0 seconds".into()));
    assert_eq!(timer.values(), vec![Duration::from_secs(180)]);
}

#[test]
fn deadline_contract_run_success() {
    let timer = Arc::new(Timer::default());
    let gate = OnnxCallGate::new("model-g".into(), timer.bounds());
    let result = gate.run("prediction", || Ok(73));
    timer.end();
    assert_eq!(result, Ok(73));
    assert_eq!(gate.dead_reason(), None);
}

#[test]
fn deadline_contract_panicking_op_is_an_op_error() {
    let gate = OnnxCallGate::new("model-p".into(), OnnxCallBounds::live());
    let result = gate.run("prediction", || -> Result<i32, EncoderError> { panic!("boom") });
    assert_eq!(result, Err(EncoderError::InferenceFailed("model-p: prediction panicked".into())));
    assert_eq!(gate.dead_reason(), Some("model-p: dead since prediction threw an error".into()));
}

#[test]
fn deadline_contract_live_timer_returns_the_answer() {
    let gate = OnnxCallGate::new("model-l".into(), OnnxCallBounds::live());
    assert_eq!(gate.run("prediction", || Ok(73)), Ok(73));
    assert_eq!(gate.dead_reason(), None);
}
