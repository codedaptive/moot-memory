// EncoderError.swift
//
// Failure classes of building or running a span encoder or a pair scorer.

import Foundation

/// Failure classes of building or running a span encoder.
public enum EncoderError: Error, Sendable, Equatable {
    /// No usable model at the resolved location: the directory, the vocab
    /// file or the compiled model is missing, or this build carries no
    /// inference runtime for the spec.
    case modelUnavailable(String)
    /// `sha256(vocab.txt)` in the model directory differs from
    /// `EncoderModelSpec.tokenizerHash`: the weights and the vocabulary the
    /// registry row describes would not agree, so nothing loads.
    case tokenizerMismatch(expected: String, actual: String)
    /// The assets are present and hash correctly but the runtime refused
    /// them (malformed weights, unsupported pooling, dimension disagreement).
    case loadFailed(String)
    /// The loaded model failed while encoding (runtime error, wrong output
    /// dimension, or a batch that came back with the wrong count).
    case inferenceFailed(String)
    /// The model's compile met a Neural Engine refusal (the Neural Engine
    /// rule): it was discarded and its cache entry removed, never used. The
    /// text says "transient": the engine load is retried later.
    case engineRefused(String)
    /// A Core AI load, entrypoint lookup or prediction did not return within
    /// its bound. The caller got this error at the bound; the Core AI call
    /// itself is left running, since it cannot be cancelled. The text names
    /// the model (the asset for a load), the step and the bound. An overrun
    /// is never retried and is never an engine refusal: the classifiers check
    /// this case, never the text.
    case deadlineExceeded(String)
    /// The model was marked dead by a prediction or lookup overrun, or by a
    /// runtime error its prediction threw; no Core AI call was made. The text
    /// names the model and the cause, never the runtime error's own text; the
    /// classifiers check this case, never the text, so a dead model is never
    /// an engine refusal. Dead is final for that loaded model.
    case modelDead(String)
}
