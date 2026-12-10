use super::norm::Norm;
use super::projection::Projection;

pub(super) struct Block {
    pub(super) attn_norm: Norm,
    pub(super) q: Projection,
    pub(super) k: Projection,
    pub(super) v: Projection,
    pub(super) o: Projection,
    pub(super) q_norm: Norm,
    pub(super) k_norm: Norm,
    pub(super) ffn_norm: Norm,
    pub(super) gate: Projection,
    pub(super) up: Projection,
    pub(super) down: Projection,
}
