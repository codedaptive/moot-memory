#if os(macOS)
struct NativeFactShape: Codable, Sendable {
    let id: String
    let label: String
    let predicates: [String]
}
#endif
