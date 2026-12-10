//! The LoRA term's fixed multiplier, from the lab's adapter recipe.
/// `e6_bonsai.SCALE` (and `export_bonsai_coreai.LORA_SCALE`): the LoRA term's
/// fixed multiplier. It is a constant of the adapter recipe, not alpha / rank.
pub const BONSAI_LORA_SCALE: f32 = 20.0;
