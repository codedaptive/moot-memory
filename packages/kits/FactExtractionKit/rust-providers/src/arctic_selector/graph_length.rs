//! The smallest listed graph that fits a token count.
/// The smallest listed graph that fits `tokens`, including [CLS] and [SEP].
/// `lengths` is the member's validated, increasing list.
pub fn graph_length(tokens: usize, lengths: &[usize]) -> Option<usize> {
    lengths.iter().copied().find(|&length| length >= tokens)
}
