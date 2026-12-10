// policy_fingerprint.rs: `policy_fingerprint`, the bound text of an index-unit policy.

use super::PASSAGE_TOKENIZER_ID;
use crate::schema_profile::CorpusIndexUnitPolicy;

pub fn policy_fingerprint(policy: CorpusIndexUnitPolicy) -> String {
    match policy {
        CorpusIndexUnitPolicy::WholeContent => "whole-content-v1".to_string(),
        CorpusIndexUnitPolicy::TokenWindows {
            window_tokens,
            overlap_tokens,
        } => format!("token-windows-v1:{PASSAGE_TOKENIZER_ID}:{window_tokens}:{overlap_tokens}"),
    }
}
