import Testing
import CorpusKit
@testable import CorpusKitProviders

@Suite("Core AI call bounds")
struct CoreAICallBoundsTests {
    @Test("live bounds are 180 seconds for load and 30 seconds for lookup and run")
    func liveBounds() {
        #expect(CoreAICallBounds.live.load == .seconds(180))
        #expect(CoreAICallBounds.live.lookup == .seconds(30))
        #expect(CoreAICallBounds.live.run == .seconds(30))
    }
}
