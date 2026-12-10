// SpanEncoderThreads.swift
//
// The span encoder's `MOOTX01_ENCODE_THREADS` setting, read for provenance.

import Foundation

/// The span encoder's thread setting, read for provenance on Apple platforms.
///
/// `MOOTX01_ENCODE_THREADS` is the number of seam calls the candle encoder runs at
/// once, where one BERT forward on the CPU otherwise leaves the machine idle. The Apple span
/// encoder runs on the Neural Engine through Core AI, which schedules its
/// own work, so this port reads the key, names it in the activation log
/// line and applies nothing: the parity ruling that keeps every serve
/// setting readable on both ports (GENIUSLOCUSKIT_INTERFACE §1.53) so a
/// benchmark log records the same environment whichever port ran.
public enum SpanEncoderThreads {
    /// The environment key both ports read.
    public static let environmentKey = "MOOTX01_ENCODE_THREADS"

    /// The configured value: a positive integer, or nil when the key is
    /// absent, empty or malformed. Never applied on Apple platforms.
    public static func configured(environment: [String: String]) -> Int? {
        guard let raw = environment[environmentKey]?.trimmingCharacters(in: .whitespaces),
              !raw.isEmpty, let value = Int(raw), value > 0 else { return nil }
        return value
    }
}
