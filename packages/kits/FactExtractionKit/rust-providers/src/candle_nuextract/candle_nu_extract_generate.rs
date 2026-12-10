use std::time::{SystemTime, UNIX_EPOCH};

use candle_core::Tensor;
use fact_extraction_kit::FactExtractionError;

use super::first_json_object::first_json_object;
use super::CandleNuExtract;

fn now_unix_milliseconds() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok()).unwrap_or(i64::MAX)
}

impl CandleNuExtract {
    /// Token context includes the prompt/template and reserved output budget.
    pub(super) fn generate(&mut self, prompt: &str) -> Result<String, FactExtractionError> {
        self.generate_with_budget(prompt, None, None)
    }

    /// Raw shaped-template generation. Input tokens are counted with this
    /// engine's loaded tokenizer and the request deadline is checked between
    /// decode steps; the resident worker remains the same model instance.
    pub fn generate_raw(&mut self, prompt: &str, maximum_input_tokens: usize,
                        deadline_unix_milliseconds: Option<i64>) -> Result<String, FactExtractionError> {
        self.generate_with_budget(prompt, Some(maximum_input_tokens), deadline_unix_milliseconds)
    }

    fn generate_with_budget(&mut self, prompt: &str, maximum_input_tokens: Option<usize>,
                            deadline_unix_milliseconds: Option<i64>) -> Result<String, FactExtractionError> {
        let encoding = self
            .tokenizer
            .encode(prompt, false)
            .map_err(|error| format!("encode NuExtract prompt: {error}"))?;
        let mut ids = encoding.get_ids().to_vec();
        let prompt_length = ids.len();
        if maximum_input_tokens.is_some_and(|maximum| prompt_length > maximum) {
            native_generation_failure("prompt exceeds shaped input-token budget",prompt_length,0,None,"");
            return Err(FactExtractionError::NeedsSubdivision("prompt exceeds shaped input-token budget".into()));
        }
        let maximum_prompt = self.context_length - self.maximum_new_tokens - 1;
        if prompt_length == 0 || prompt_length > maximum_prompt {
            native_generation_failure("prompt exceeds token context including output reserve",prompt_length,0,None,"");
            return Err(FactExtractionError::NeedsSubdivision("prompt exceeds token context including output reserve".into()));
        }
        if prompt_length > self.prefill_tokens {
            native_generation_failure("prompt exceeds the fixed prefill shape",prompt_length,0,None,"");
            return Err(FactExtractionError::NeedsSubdivision("prompt exceeds the fixed prefill shape".into()));
        }

        let mut stopped_on=None;
        for step in 0..self.maximum_new_tokens {
            if deadline_unix_milliseconds.is_some_and(|deadline|
                now_unix_milliseconds() >= deadline) {
                return Err(FactExtractionError::TimedOut("shaped generation deadline elapsed".into()));
            }
            let (input_ids, offset) = if step == 0 {
                (ids.as_slice(), 0)
            } else {
                (&ids[ids.len() - 1..], ids.len() - 1)
            };
            let input = Tensor::from_slice(input_ids, (1, input_ids.len()), &self.device)
                .map_err(|error| format!("build NuExtract input tensor: {error}"))?;
            let logits = self
                .model
                .forward(&input, offset)
                .map_err(|error| format!("run NuExtract forward pass: {error}"))?;
            let logits = logits
                .squeeze(0)
                .map_err(|error| format!("read NuExtract logits: {error}"))?;
            let next = logits
                .argmax(0)
                .and_then(|value| value.to_scalar::<u32>())
                .map_err(|error| format!("select NuExtract token: {error}"))?;
            if self.stop_tokens.contains(&next) {
                stopped_on=Some(next);
                break;
            }
            ids.push(next);
            let decoded = self
                .tokenizer
                .decode(&ids[prompt_length..], true)
                .map_err(|error| format!("decode NuExtract output: {error}"))?;
            // The generation ends at its first complete JSON object, which is the
            // whole output: what a token carries past the closing brace (the
            // model's newline before end-of-sequence) is not content. Swift twin:
            // `CoreAINuExtractEngine.generate` (`NuExtractFactCodec.firstJSONObject`).
            if let Some(object) = first_json_object(&decoded) {
                return Ok(object.to_string());
            }
        }
        let decoded = self
            .tokenizer
            .decode(&ids[prompt_length..], true)
            .map_err(|error| format!("decode NuExtract output: {error}"))?;
        match first_json_object(&decoded) {
            Some(object) => Ok(object.to_string()),
            None => {
                native_generation_failure("output ended without a complete JSON object",prompt_length,ids.len()-prompt_length,stopped_on,&decoded);
                Err(FactExtractionError::NeedsSubdivision("output ended without a complete JSON object".into()))
            }
        }
    }
}

/// Explicit private-lab diagnostics only; ordinary worker output contains no text.
fn native_generation_failure(reason:&str,input_tokens:usize,output_tokens:usize,stop_token:Option<u32>,raw:&str) {
    if std::env::var("MOOT_NATIVE_FACT_DIAGNOSTICS").as_deref()!=Ok("1") {return;}
    eprintln!("NATIVE_GENERATION_FAILURE {}",serde_json::json!({"reason":reason,"inputTokens":input_tokens,
        "outputTokens":output_tokens,"stopToken":stop_token,"rawOutput":raw.chars().take(32768).collect::<String>(),
        "rawOutputClipped":raw.chars().count()>32768}));
}
