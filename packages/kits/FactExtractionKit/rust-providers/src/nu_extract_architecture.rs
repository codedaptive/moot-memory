//! The NuExtract model families the Tiny engine loads.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NuExtractArchitecture {
    /// NuExtract 1.5 tiny, based on Qwen2.5 0.5B.
    Qwen2,
}

impl NuExtractArchitecture {
    pub fn argument(self) -> &'static str {
        match self {
            Self::Qwen2 => "qwen2",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tiny_architecture_decodes() {
        assert_eq!(serde_json::from_str::<NuExtractArchitecture>("\"qwen2\"").unwrap(),NuExtractArchitecture::Qwen2);
        for architecture in ["phi3", "qwen35"] {
            assert!(serde_json::from_value::<NuExtractArchitecture>(serde_json::json!(architecture)).is_err());
        }
    }
}
