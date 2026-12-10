// SpanEncoder+Defaults.swift
//
// Default placement and engine re-attempt for every `SpanEncoder`.

import Foundation

public extension SpanEncoder {
    /// Default: no compute-unit choice to report.
    func computePlacement() async -> ComputePlacement? { nil }
    /// Default: nothing to re-attempt.
    func reattemptEngine() async {}
}
