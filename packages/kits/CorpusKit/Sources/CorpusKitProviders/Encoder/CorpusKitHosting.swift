import CorpusKit
import Foundation
import ModelRuntimeKit

/// CorpusKit's models under a `ModelHost` (ModelRuntimeKit): the loaders a
/// model host builds the span encoder and the pair scorer with, through this
/// kit's factories.
public enum CorpusKitHosting {
    /// The span encoder a host knows: the bundled Arctic encoder (`EncoderModelSeed`).
    public static let spanEncoderModelID = EncoderModelSeed.modelID
    /// The pair scorer a host knows: MiniLM (`CrossEncoderProfile.minilmL6`).
    public static let pairScorerModelID = CrossEncoderProfile.minilmL6.modelID

    /// The Arctic encoder's spec, from the bundled seed.
    static let arcticSpec = EncoderModelSpec(
        modelID: EncoderModelSeed.modelID, modelVersion: EncoderModelSeed.modelVersion, dim: EncoderModelSeed.dim,
        queryPrefix: EncoderModelSeed.queryPrefix, docPrefix: EncoderModelSeed.docPrefix,
        pooling: EncoderModelSeed.pooling == "cls" ? .cls : .mean, tokenizerHash: EncoderModelSeed.tokenizerHash,
        windowWords: EncoderModelSeed.windowWords, overlapDivisor: EncoderModelSeed.overlapDivisor,
        maxSpans: EncoderModelSeed.maxSpans, maxSequence: EncoderModelSeed.maxSequence)

    /// The Arctic encoder's loader over the model directory `directory`. An
    /// engine refusal is a `ModelEngineRefusal`, so the host reports it waiting.
    public static func spanEncoderLoader(directory: URL) -> ModelHostLoaders.SpanEncoderLoader {
        { model, unit in
            HostedEncoder(model: model, encoder: try await refusing(model) {
                try await SpanEncoderFactory.make(spec: arcticSpec, modelDirectory: directory, computeUnit: placementUnit(unit))
            })
        }
    }

    /// MiniLM's loader over the model directory `directory`.
    public static func pairScorerLoader(directory: URL) -> ModelHostLoaders.PairScorerLoader {
        { model, unit in
            HostedScorer(model: model, scorer: try await refusing(model) {
                try await PairScorerFactory.make(profile: .minilmL6, modelDirectory: directory,
                                                 computeUnit: placementUnit(unit))
            })
        }
    }

    static func placementUnit(_ unit: ModelComputeUnit) -> ComputePlacement.Unit {
        switch unit {
        case .neuralEngine: .neuralEngine
        case .gpu: .gpu
        case .cpu: .cpu
        }
    }

    static func hosted(_ placement: ComputePlacement?) -> HostedPlacement? {
        placement.map { placement in
            let unit: ModelComputeUnit = switch placement.unit {
            case .neuralEngine: .neuralEngine
            case .gpu: .gpu
            case .cpu: .cpu
            }
            return HostedPlacement(unit: unit, fallbackReason: placement.fallbackReason)
        }
    }

    /// `work` (a load or a run), its engine refusal (`EngineLoadPolicy.isRefusal`)
    /// as a `ModelEngineRefusal` of `model`.
    static func refusing<T>(_ model: String, _ work: () async throws -> T) async throws -> T {
        do { return try await work() } catch where EngineLoadPolicy.isRefusal(error) {
            throw ModelEngineRefusal(model: model, reason: EngineLoadPolicy.reason(error))
        }
    }

    /// An encoder under the host; a run the engine refused is a
    /// `ModelEngineRefusal`, so the host drops it and it waits.
    struct HostedEncoder: HostedSpanEncoder {
        let model: String
        let encoder: any SpanEncoder

        func encode(_ texts: [String], as kind: HostedTextKind) async throws -> [[Float]] {
            try await CorpusKitHosting.refusing(model) {
                switch kind {
                case .span: return try await encoder.encodeSpans(texts)
                case .query:
                    var vectors: [[Float]] = []
                    for text in texts { vectors.append(try await encoder.encodeQuery(text)) }
                    return vectors
                }
            }
        }

        func hostedPlacement() async -> HostedPlacement? { CorpusKitHosting.hosted(await encoder.computePlacement()) }
    }

    /// A scorer under the host; its refusals as for `HostedEncoder`.
    private struct HostedScorer: HostedPairScorer {
        let model: String
        let scorer: any PairScorer

        func score(query: String, passages: [String]) async throws -> [Float] {
            try await CorpusKitHosting.refusing(model) { try await scorer.score(query: query, spans: passages) }
        }

        func hostedPlacement() async -> HostedPlacement? { CorpusKitHosting.hosted(await scorer.computePlacement()) }
    }
}
