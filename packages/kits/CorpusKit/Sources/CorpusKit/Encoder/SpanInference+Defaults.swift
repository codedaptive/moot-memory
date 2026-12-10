// SpanInference+Defaults.swift
//
// Default placement and engine re-attempt for every `SpanInference`.

import Foundation

public extension SpanInference {
    /// Default: no compute-unit choice to report.
    func computePlacement() async -> ComputePlacement? { nil }
    /// Default: nothing to re-attempt.
    func reattemptEngine() async {}
}
