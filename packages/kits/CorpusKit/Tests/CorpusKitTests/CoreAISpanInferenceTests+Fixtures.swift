// CoreAISpanInferenceTests fixtures: the helpers, fakes and fixtures its test files share.

import Foundation
import Testing
import CoreAI
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

extension CoreAISpanInferenceTests {
    /// The product's six shapes, as an asset's function
    /// names list them, in no particular order.
    static let productNames = ["r16_l128", "r1_l512", "r1_l32", "r64_l128", "r16_l256", "r1_l64"]

    static let product = try! ShapeLadder(entrypointNames: productNames)
}
