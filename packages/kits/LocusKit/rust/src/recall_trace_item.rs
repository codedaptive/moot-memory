//! RecallTraceItem — the "later two-source reward" hook noun.
//!
//! Every recall operation stamps one
//! `RecallTraceItem` per returned drawer row so the reward path can
//! later distinguish rows the user acted on (`used == true`) from rows
//! returned but ignored (`used == false`). Bradley-Terry (cookbook §8.12)
//! consumes this distinction when computing tournament weights.
//!
//! The `used` flag is bit 0 of `operational_bitmap` — no stored `bool`
//! field appears on this struct (schema invariant: all boolean state lives
//! in Int64 bitmap fields). The accessor method follows the canonical
//! bitmap-patterns contract.
//!
//! ## Bitmap reservation for RecallTraceItem.operational_bitmap
//!
//!   bit 0   used          ASSIGNED — true when the recalled row was
//!                         subsequently acted on by the reward path.
//!   bits 1–63  FREE (63 bits headroom).

mod recall_trace_item_methods;
mod recall_trace_item_struct;
#[cfg(test)]
mod tests;

pub use self::recall_trace_item_struct::RecallTraceItem;
