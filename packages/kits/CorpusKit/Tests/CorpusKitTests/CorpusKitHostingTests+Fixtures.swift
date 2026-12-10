// CorpusKitHostingTests fixtures: the helpers, fakes and fixtures its test files share.

import Foundation
import Testing
import CoreAI
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

extension CorpusKitHostingTests {
    /// A span encoder whose runs the engine refuses.
    struct RefusingEncoder: SpanEncoder {
        var spec: EncoderModelSpec { .floor }
        func encodeQuery(_ text: String) async throws -> [Float] { throw EncoderError.engineRefused("refused on run (transient)") }
        func encodeSpans(_ spans: [String]) async throws -> [[Float]] { throw EncoderError.engineRefused("refused on run (transient)") }
    }
}
