//! A lookup's bounded wait for a fall-back (`wait_for_move`) on its own thread,
//! with the fake timer on another, and a panicking fall-back walk ending its
//! `FallBackWatch` when its `Moving` guard drops.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use corpus_kit::encoder::EncoderError;
use corpus_kit_providers::deadline_test_seams::{wait_for_move, FallBackWatch, Moving};
use crate::deadline_contract::{Latch, Timer};

/// A state holding the watch, as the set's `GraphState` does.
#[derive(Default)]
struct State(FallBackWatch);

impl AsMut<FallBackWatch> for State {
    fn as_mut(&mut self) -> &mut FallBackWatch { &mut self.0 }
}

const LOOKUP: Duration = Duration::from_secs(45);

/// A thread that registers with the watch and waits for the move, its bound 45 s.
fn waiter(state: &Arc<Mutex<State>>, timer: &Arc<Timer>) -> thread::JoinHandle<Result<(), EncoderError>> {
    let channel = state.lock().unwrap().0.watch();
    let bounds = timer.bounds();
    thread::spawn(move || wait_for_move(&bounds, LOOKUP, LOOKUP, "model-w", "entrypoint 'r1_l128' lookup", channel))
}

#[test]
fn deadline_contract_fall_back_wait_expires_at_lookup_bound() {
    let state = Arc::new(Mutex::new(State::default()));
    state.lock().unwrap().0.begin();
    let timer = Arc::new(Timer::default());
    let waiting = waiter(&state, &timer);
    timer.end();
    assert_eq!(waiting.join().unwrap(), Err(EncoderError::DeadlineExceeded(
        "model-w: entrypoint 'r1_l128' lookup did not return within 45.0 seconds".into())));
    assert_eq!(timer.values(), vec![Duration::from_secs(45)]);
    assert!(state.lock().unwrap().0.moving());
}

#[test]
fn deadline_contract_fall_back_end_wakes_waiter() {
    let state = Arc::new(Mutex::new(State::default()));
    state.lock().unwrap().0.begin();
    let timer = Arc::new(Timer::default());
    let waiting = waiter(&state, &timer);
    timer.started.wait();
    state.lock().unwrap().0.end();
    assert_eq!(waiting.join().unwrap(), Ok(()));
    assert!(!state.lock().unwrap().0.moving());
    timer.end();
}

#[test]
fn deadline_contract_panicking_fall_back_ends_on_drop() {
    let state = Arc::new(Mutex::new(State::default()));
    state.lock().unwrap().0.begin();
    let (built, go) = (Arc::new(Latch::default()), Arc::new(Latch::default()));
    let (shared, built_a, go_a) = (Arc::clone(&state), Arc::clone(&built), Arc::clone(&go));
    let walk = thread::spawn(move || {
        let _moving = Moving::new(&*shared);
        built_a.open();
        go_a.wait();
        panic!("the fall-back walk panicked");
    });
    built.wait();
    let timer = Arc::new(Timer::default());
    let waiting = waiter(&state, &timer);
    timer.started.wait();
    go.open();
    assert!(walk.join().is_err());
    assert_eq!(waiting.join().unwrap(), Ok(()));
    assert!(!state.lock().unwrap().0.moving());
    timer.end();
}
