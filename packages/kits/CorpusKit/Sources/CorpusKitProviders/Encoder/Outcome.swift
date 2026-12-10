// Outcome.swift
//
// How one bounded wait of `CoreAICallGate` ended (the wait: `CoreAICallGate+Wait.swift`).

import CorpusKit

/// How one bounded wait ended.
enum Outcome<T: Sendable>: Sendable {
    case value(T), failure(any Error), overrun, cancelled

    init(_ op: () async throws -> T) async {
        do { self = .value(try await op()) } catch { self = .failure(error) }
    }

    /// The value or the error; an overrun calls `overran` with its cause, then throws `.deadlineExceeded` naming
    /// `name` (the model, or a first load's asset).
    func get(_ name: String, _ step: String, _ bound: Duration, overran: (String) -> Void) throws -> T {
        switch self {
        case .value(let value): return value
        case .failure(let error): throw error
        case .overrun:
            let cause = "\(step) did not return within \(bound)"
            overran(cause)
            throw EncoderError.deadlineExceeded("\(name): \(cause)")
        case .cancelled: throw CancellationError()
        }
    }
}
