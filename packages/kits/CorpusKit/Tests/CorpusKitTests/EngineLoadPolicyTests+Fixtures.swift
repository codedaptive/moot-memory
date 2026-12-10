// EngineLoadPolicyTests fixtures shared by the split files of the suite declared in EngineLoadPolicyTests.swift.

import Foundation
import Testing
import CoreAI
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

extension EngineLoadPolicyTests {
    func policy(_ log: AttemptLog) -> EngineLoadPolicy {
        EngineLoadPolicy(
            tries: 3, backoff: [.milliseconds(500), .milliseconds(1500)], reattemptInterval: .seconds(60),
            sleep: { await log.slept($0) }, now: { ContinuousClock.now })
    }

    /// Records the policy's attempts and waits.
    actor AttemptLog {
        var attempts: [ComputePlacement.Unit] = []
        var sleeps: [Duration] = []
        func record(_ attempt: ComputePlacement.Unit) { attempts.append(attempt) }
        func slept(_ duration: Duration) { sleeps.append(duration) }
    }

    /// Counts the refusal notes a policy makes.
    final class NoteCount: @unchecked Sendable {
        private let lock = NSLock()
        private var count = 0
        var value: Int { lock.withLock { count } }
        func add() { lock.withLock { count += 1 } }
    }

    struct BrokenAsset: Error, CustomStringConvertible {
        var description: String { "malformed asset" }
    }

    /// The error Core AI raises when the engine has no program slot free.
    struct TransientRefusal: Error, CustomStringConvertible {
        var description: String {
            "Error Domain=com.apple.appleneuralengine Code=54 \"Program load failed — no ANE resources (transient; retry)\""
        }
    }

    /// The error Core AI raises when the GPU cannot take the program.
    struct GPURefusal: Error, CustomStringConvertible {
        var description: String { "no GPU program" }
    }

    /// What the engine does with a re-attempt from the CPU.
    enum CPUReattempt: CaseIterable, Sendable { case accepts, broken, refusedUnderWait }
}
