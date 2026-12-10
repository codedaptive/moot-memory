//! Where a loaded encoder runs.
//!
//! The unit is the load path the seam took, not a placement proof: the ONNX
//! seams register the provider lists for the requested unit (on macOS Core
//! ML with the Neural Engine, then Core ML with the GPU, then the CPU
//! provider; `onnx_graph_set.rs`) and report the unit of the list a session
//! accepted, with the requested unit's refusal as the fallback reason when
//! it is another. A stack sample of the serving process is the proof of
//! where a graph ran. A factory-built candle seam runs on the CPU and reports
//! `cpu (fallback: …)` when the engine or the GPU was requested
//! (`candle_placement.rs`), nothing (`None`, printed `cpu`) for a CPU request.

mod compute_placement_display;
mod compute_placement_impl;
mod placement_unit;

pub use placement_unit::PlacementUnit;

/// The unit a model was loaded for, with the refusal that moved it off its
/// target when one did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputePlacement {
    pub unit: PlacementUnit,
    /// Why the model is not on its target unit; `None` when it is.
    pub fallback_reason: Option<String>,
    /// The runtime's name for the provider that was registered (`coreml`,
    /// `cpu`, `cuda`, ...), for the load line.
    pub provider: String,
}

#[cfg(test)]
mod tests;
