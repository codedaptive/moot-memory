// PairInference+Defaults.swift
//
// Default fixed length, placement and engine re-attempt for every `PairInference`.

import Foundation

public extension PairInference {
    /// Default: no fixed sequence length known. Test doubles and runtimes
    /// that do not constrain the input shape return `nil`.
    var fixedLength: Int? { nil }
    /// Default: no compute-unit choice to report.
    func computePlacement() async -> ComputePlacement? { nil }
    /// Default: nothing to re-attempt.
    func reattemptEngine() async {}
}
