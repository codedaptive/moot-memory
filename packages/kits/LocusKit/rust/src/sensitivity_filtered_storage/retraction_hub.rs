use super::*;

/// The lock orders registration, held delivery and fan-out without holding it
#[derive(Default)]
pub(super) struct RetractionHub {
    pub(super) next_id: u64,
    pub(super) ever_subscribed: bool,
    pub(super) outputs: BTreeMap<u64, Sender<TableChange>>,
    pub(super) held: Vec<TableChange>,
}
