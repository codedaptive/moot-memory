/// One Core AI graph input's shape and scalar type, as the id-form readers
/// (`CrossEncoderV2IDForm`, `ArcticIDForm`, `GliclassWindowInputs.EmbedForm`) see it. It carries no Core AI
/// type, so the form choices are unit-tested without an asset;
/// `GraphInput.inputs(of:)` maps a loaded function's descriptors into it.
struct GraphInput: Equatable, Sendable {
    /// The scalar types an id form names; every other type is `other`.
    enum Scalar: Equatable, Sendable {
        case int16, int32, float16, other
    }

    let shape: [Int]
    let scalar: Scalar
}
