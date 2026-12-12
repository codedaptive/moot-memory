#if os(macOS) && canImport(CoreAI)
import CoreAI

extension GraphInput {
    static func inputs(of function: InferenceFunction) -> [String: GraphInput] {
        values(function.descriptor.inputNames) { function.descriptor.inputDescriptor(of: $0) }
    }

    static func outputs(of function: InferenceFunction) -> [String: GraphInput] {
        values(function.descriptor.outputNames) { function.descriptor.outputDescriptor(of: $0) }
    }

    private static func values(_ names: [String], _ descriptor: (String) -> InferenceValue.Descriptor?) -> [String: GraphInput] {
        var values: [String: GraphInput] = [:]
        for name in names {
            guard case .ndArray(let array)? = descriptor(name) else {
                values[name] = GraphInput(shape: [], scalar: .other)
                continue
            }
            let scalar: Scalar = switch array.scalarType {
            case .int16: .int16
            case .int32: .int32
            case .float16: .float16
            default: .other
            }
            values[name] = GraphInput(shape: array.shape, scalar: scalar)
        }
        return values
    }
}
#endif
