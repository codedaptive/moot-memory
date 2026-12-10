//! Bounds every ONNX Runtime call of one loaded graph set and keeps its dead
//! mark. Each call runs on its own helper thread; the caller waits on one
//! channel for the first of the call's answer and its bound. ONNX calls
//! cannot be cancelled, so a call that loses is left running: it keeps its
//! helper thread, its inputs, the session it runs (and that session's device
//! memory) and that session's mutex, and nothing reclaims them. Its late
//! answer is dropped.
//!
//! The gate and its marks are here; its calls are in `onnx_call_gate/gate_calls.rs`
//! and the bounded wait (`Outcome`, `call`, `settle`) in `onnx_call_gate/call.rs`.

use std::sync::Mutex;

use crate::onnx_call_bounds::OnnxCallBounds;

mod call;
mod gate_calls;

/// One loaded set's bounded ONNX calls and its dead mark (final for that set).
pub struct OnnxCallGate {
    model: String,
    bounds: OnnxCallBounds,
    marks: Mutex<Marks>,
}

#[derive(Default)]
struct Marks {
    dead: Option<String>,
    reattempts_ended: bool,
}
