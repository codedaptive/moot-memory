// MARK: - UUID hash text

/// The text a fingerprint hashes for a UUID: uppercase and hyphenated, the form of
/// Swift's `UUID.uuidString`, so both ports hash the same bytes (LOCUSKIT_SPEC § 5 B-7c).
/// `Uuid::to_string()` is lowercase and must never feed a fingerprint: every letter in
/// a UUID would change the hash and the ports would store different fingerprints for
/// the same drawer. It also spells the lineage id in the supersession cascade and
/// fold-in audit reasons; how an id is stored is not changed by it.
pub fn uuid_text(id: &uuid::Uuid) -> String {
    id.hyphenated().encode_upper(&mut uuid::Uuid::encode_buffer()).to_owned()
}
