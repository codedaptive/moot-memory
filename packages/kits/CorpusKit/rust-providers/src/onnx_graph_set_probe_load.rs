//! Which of the gate's bounded loads creates `OnnxGraphSet`'s probe session.

use crate::onnx_call_bounds::OnnxCallBounds;

/// Which bounded call creates a probe session.
#[derive(Clone, Copy)]
pub(super) enum ProbeLoad<'a> {
    /// The first load, in `open_with`, before the set exists.
    First(&'a OnnxCallBounds),
    /// A fall-back after a later shape's refused engine plan.
    FallBack,
}
