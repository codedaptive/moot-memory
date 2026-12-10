use super::errors::invalid;
use candle_core::{Module, Tensor};
use fact_extraction_kit::FactExtractionError;
use std::collections::HashMap;

/// `torch.nn.LayerNorm`'s default epsilon, which the heads' norms use.
const HEADS_LAYER_NORM_EPS: f64 = 1e-5;

/// One of `e6_heads.make_head`'s heads: Linear → GELU, then (Linear →
/// LayerNorm → GELU) per hidden layer, then Linear. Runs on the CPU in f32.
pub(super) struct Head {
    input: candle_nn::Linear,
    hidden: Vec<(candle_nn::Linear, candle_nn::LayerNorm)>,
    pub(super) output: candle_nn::Linear,
}

impl Head {
    pub(super) fn take(tensors: &mut HashMap<String, Tensor>, prefix: &str, width_in: usize) -> Result<Self, FactExtractionError> {
        let mut get = |name: String| tensors.remove(&name).ok_or_else(|| invalid(format!("the heads have no {name}")));
        let linear = |w: Tensor, b: Tensor, cols: usize| -> Result<candle_nn::Linear, FactExtractionError> {
            let (rows, c) = w.dims2().map_err(|_| invalid("a head weight is not a matrix"))?;
            if c != cols || b.dims() != [rows] {
                return Err(invalid("a head layer has the wrong shape"));
            }
            Ok(candle_nn::Linear::new(w, Some(b)))
        };
        let input = linear(get(format!("{prefix}.inp.weight"))?, get(format!("{prefix}.inp.bias"))?, width_in)?;
        let width = input.weight().dims()[0];
        let mut hidden = Vec::new();
        for i in 0.. {
            let Ok(w) = get(format!("{prefix}.hidden.{i}.weight")) else { break };
            let lin = linear(w, get(format!("{prefix}.hidden.{i}.bias"))?, width)?;
            let (nw, nb) = (get(format!("{prefix}.norms.{i}.weight"))?, get(format!("{prefix}.norms.{i}.bias"))?);
            if nw.dims() != [width] || nb.dims() != [width] {
                return Err(invalid("a head norm has the wrong shape"));
            }
            hidden.push((lin, candle_nn::LayerNorm::new(nw, nb, HEADS_LAYER_NORM_EPS)));
        }
        let output = linear(get(format!("{prefix}.out.weight"))?, get(format!("{prefix}.out.bias"))?, width)?;
        Ok(Self { input, hidden, output })
    }

    pub(super) fn forward(&self, x: &Tensor) -> candle_core::Result<Tensor> {
        let mut x = self.input.forward(x)?.gelu_erf()?;
        for (lin, norm) in &self.hidden {
            x = norm.forward(&lin.forward(&x)?)?.gelu_erf()?;
        }
        self.output.forward(&x)
    }
}
