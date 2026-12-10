/// The lab's token cap for every judge text (`e6_heads.MAX_LEN - 1`): a heads
/// state keeps its last 2,047 tokens and an answer its first 2,047. It is also
/// the largest `max_tokens` a package may state, so the package's limit, not
/// the lab's 2,048-token LoRA refusal (`e6_bonsai.MAXTOK`), is the one a text meets.
pub const BONSAI_TEXT_TOKEN_CAP: usize = 2047;
