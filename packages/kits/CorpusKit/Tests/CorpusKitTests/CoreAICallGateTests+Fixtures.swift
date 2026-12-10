// CoreAICallGateTests fixtures shared by the split files of the suite declared in CoreAICallGateTests.swift.

import Dispatch
import Foundation
import Testing
import CorpusKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

extension CoreAICallGateTests {
    final class NeverTimer: @unchecked Sendable {
        private let lock = NSLock()
        private var cancelled = false
        private var waiter: CheckedContinuation<Void, Never>?

        func wait() async throws {
            await withTaskCancellationHandler {
                await withCheckedContinuation { continuation in
                    let resume = lock.withLock {
                        if cancelled { return true }
                        waiter = continuation
                        return false
                    }
                    if resume { continuation.resume() }
                }
            } onCancel: {
                let continuation = lock.withLock {
                    cancelled = true
                    let saved = waiter
                    waiter = nil
                    return saved
                }
                continuation?.resume()
            }
            try Task.checkCancellation()
        }
    }

    static func bounds(_ recorder: DurationRecorder = DurationRecorder(),
                        sleep: @escaping @Sendable (Duration) async throws -> Void) -> CoreAICallBounds {
        CoreAICallBounds(load: .seconds(180), lookup: .seconds(45), run: .seconds(30), sleep: { duration in
            recorder.add(duration)
            try await sleep(duration)
        })
    }

    struct RuntimeFault: Error, CustomStringConvertible, Equatable {
        let marker: Int
        var description: String { "transient KernelError \(marker)" }
    }

    struct LookupFault: Error, Equatable {
        let marker: Int
    }

    final class SyncStall: @unchecked Sendable {
        let started = DispatchSemaphore(value: 0)
        let release = DispatchSemaphore(value: 0)
        let finished = DispatchSemaphore(value: 0)

        func wait() {
            started.signal()
            release.wait()
            finished.signal()
        }

        func waitFor(_ semaphore: DispatchSemaphore) async {
            await withCheckedContinuation { continuation in
                DispatchQueue.global().async {
                    semaphore.wait()
                    continuation.resume()
                }
            }
        }
    }

    actor LookupCaller {
        let gate: CoreAICallGate
        init(gate: CoreAICallGate) { self.gate = gate }

        func lookup(_ stall: SyncStall) async throws -> Int {
            try await gate.lookup("entrypoint") {
                stall.wait()
                return 1
            }
        }

        func otherCall() -> Int { 42 }
    }
}
