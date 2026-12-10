//! The placement a candle seam reports. candle runs these encoders on the
//! CPU (`Device::Cpu` in `candle_provider/inner/candle_nl_provider.rs` and
//! `candle_pair_scorer/inner/candle_pair_scorer.rs`),
//! so a request for the Neural Engine or the GPU (the estate's
//! `encoder.compute_unit` or `encoder.bulk_compute_unit`) falls back to the
//! CPU, and the fallback is reported rather than silent: the seam is wrapped
//! to report `cpu (fallback: candle runs on the CPU; <unit> requested)`. A
//! CPU request is the seam as it is, which reports no placement (printed
//! `cpu`). Swift has no candle runtime; its Core AI seams honour the unit.

use corpus_kit::encoder::{ComputePlacement, EncoderError, PairInference, PlacementUnit, SpanInference};

/// The fallback a candle seam reports for a request of `unit`.
fn fallback(unit: PlacementUnit) -> ComputePlacement {
    ComputePlacement::fallback(
        PlacementUnit::Cpu,
        "candle",
        format!("candle runs on the CPU; {} requested", unit.as_str()),
    )
}

/// `inner`, reporting the CPU fallback when `unit` is not the CPU.
pub fn span_on_cpu(inner: Box<dyn SpanInference>, unit: PlacementUnit) -> Box<dyn SpanInference> {
    if unit == PlacementUnit::Cpu {
        inner
    } else {
        Box::new(CandleSpan { inner, placement: fallback(unit) })
    }
}

/// `inner`, reporting the CPU fallback when `unit` is not the CPU.
pub fn pair_on_cpu(inner: Box<dyn PairInference>, unit: PlacementUnit) -> Box<dyn PairInference> {
    if unit == PlacementUnit::Cpu {
        inner
    } else {
        Box::new(CandlePair { inner, placement: fallback(unit) })
    }
}

/// A candle span seam with its reported placement.
struct CandleSpan {
    inner: Box<dyn SpanInference>,
    placement: ComputePlacement,
}

impl SpanInference for CandleSpan {
    fn pooled_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EncoderError> {
        self.inner.pooled_batch(texts)
    }

    fn compute_placement(&self) -> Option<ComputePlacement> {
        Some(self.placement.clone())
    }
}

/// A candle pair seam with its reported placement.
struct CandlePair {
    inner: Box<dyn PairInference>,
    placement: ComputePlacement,
}

impl PairInference for CandlePair {
    fn backend(&self) -> &str {
        self.inner.backend()
    }

    fn logits(&self, query: &str, spans: &[&str]) -> Result<Vec<f32>, EncoderError> {
        self.inner.logits(query, spans)
    }

    fn compute_placement(&self) -> Option<ComputePlacement> {
        Some(self.placement.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Plain;
    impl SpanInference for Plain {
        fn pooled_batch(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EncoderError> {
            Ok(texts.iter().map(|_| vec![1.0]).collect())
        }
    }

    /// The decision record's Rust tests, restated to the runtimes: a candle
    /// seam asked for the engine or the GPU reports the fallback to `cpu`; a
    /// CPU request reports nothing (printed `cpu`).
    #[test]
    fn a_candle_seam_reports_its_cpu_fallback() {
        assert_eq!(
            span_on_cpu(Box::new(Plain), PlacementUnit::NeuralEngine).compute_placement().map(|p| p.to_string()),
            Some("cpu (fallback: candle runs on the CPU; neural-engine requested)".into())
        );
        assert_eq!(
            span_on_cpu(Box::new(Plain), PlacementUnit::Gpu).compute_placement().map(|p| p.to_string()),
            Some("cpu (fallback: candle runs on the CPU; gpu requested)".into())
        );
        assert_eq!(span_on_cpu(Box::new(Plain), PlacementUnit::Cpu).compute_placement(), None);
        assert_eq!(span_on_cpu(Box::new(Plain), PlacementUnit::Gpu).pooled_batch(&["a"]).unwrap(), vec![vec![1.0]]);
    }
}
