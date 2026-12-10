//! Token ids padded to a graph length, with their mask.
/// Pads fitting token ids to `length` with the tokenizer's [PAD] id and a zero mask.
/// Real tokens have mask 1; callers select a graph at least as long as `ids`.
pub fn padded_inputs(ids: &[u32], length: usize, pad_id: u32) -> (Vec<u32>, Vec<u32>) {
    let mut padded = ids.to_vec();
    padded.resize(length, pad_id);
    let mut mask = vec![1; ids.len()];
    mask.resize(length, 0);
    (padded, mask)
}
