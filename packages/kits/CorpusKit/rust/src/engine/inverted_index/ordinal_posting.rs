// ordinal_posting.rs: `OrdinalPosting`, one posting inside the index by item ordinal.

use super::item_ordinal::ItemOrdinal;

/// One posting inside the index: the item's ordinal and its quantized impact.
#[derive(Debug, Clone, Copy)]
pub(super) struct OrdinalPosting {
    pub(super) ordinal: ItemOrdinal,
    pub(super) impact: i32,
}
