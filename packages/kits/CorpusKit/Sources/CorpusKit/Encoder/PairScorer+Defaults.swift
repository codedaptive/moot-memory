// PairScorer+Defaults.swift
//
// Default placement and engine re-attempt for every `PairScorer`.

import Foundation

public extension PairScorer {
    /// Default: no compute-unit choice to report.
    func computePlacement() async -> ComputePlacement? { nil }
    /// Default: nothing to re-attempt.
    func reattemptEngine() async {}
}
