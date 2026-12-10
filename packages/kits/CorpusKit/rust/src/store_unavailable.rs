use crate::error::CorpusKitError;

/// A lower kit's failure as `StoreUnavailable` in the R-220 form (CORPUSKIT_SPEC § 6): the
/// operation's context, then the lower-kit error's Debug text, so the variant and its fields
/// survive into the message.
pub(crate) fn store_unavailable(op: &str, error: impl std::fmt::Debug) -> CorpusKitError {
    CorpusKitError::StoreUnavailable(format!("{op}: {error:?}"))
}
