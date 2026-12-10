/// The finder member receipt bypass, the estate row
/// `fact_extraction.receipt_bypass` (`on` or `off`; unset is `off`). On, a
/// finder member with no `export-receipt.json` at all is admitted, charged the
/// sum of its installed file bytes, instead of being refused; a member that
/// carries a receipt is still charged from it, and a receipt that is present
/// but symlinked, malformed or below the installed bytes is still refused. It
/// covers finder members only: the Tiny extractor, the judge and the standalone
/// Arctic selector always need their receipts. The installed bytes understate
/// a model's real peak, so the bypass is a build-test path, not a measured
/// admission. Swift: `FactReceiptBypass`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FactReceiptBypass {
    On,
    #[default]
    Off,
}

impl FactReceiptBypass {
    /// The switch named `on` or `off`.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
    /// Its setting name.
    pub fn name(self) -> &'static str {
        match self {
            Self::On => "on",
            Self::Off => "off",
        }
    }
    /// The line logged once for each finder member admitted without a receipt,
    /// the same text in both ports: `model` is the member's directory name,
    /// `charged_bytes` the admission figure (its installed file bytes).
    pub fn admission_line(model: &str, charged_bytes: i64) -> String {
        format!(
            "mootx01: {model} admitted without a receipt (fact_extraction.receipt_bypass on), \
             charged its installed file bytes: {charged_bytes}"
        )
    }
}
