/// The refusal for a judge text of `tokens` tokens when the package takes at
/// most `max_tokens`, or `None` when it fits. The package states its limit
/// (`max_tokens`, the Core AI base's fixed input length, which the candle
/// package carries too), so both ports refuse the same texts with this same
/// reason. A refused text fails the source as `InferenceFailed`.
pub fn length_refusal(tokens: usize, max_tokens: usize) -> Option<String> {
    (tokens > max_tokens).then(|| format!("bonsai judge: text is {tokens} tokens, over the package's max_tokens {max_tokens}"))
}
