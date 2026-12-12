#if canImport(OSLog) && canImport(CoreAI)
import Foundation
import Testing
import CorpusKit
import ModelRuntimeKit
@testable import CorpusKitProviders
import CorpusKitTestSupport

/// A refused compile is never cached or used; a purged specialization is cleared
/// and retried. These tests script the process log (`CoreAIEngineGuard.$logReader`).
private struct GuardFixture {
    let root: URL
    let asset: URL
    let cacheRoot: URL
    let entry: URL

    /// A `.aimodel` with a `main.hash`, and its compiled entry planted for this process.
    init() throws {
        let fm = FileManager.default
        root = TestScratch.directory.appendingPathComponent("engine-guard-\(UUID().uuidString)")
        asset = root.appendingPathComponent("encoder.aimodel")
        try fm.createDirectory(at: asset, withIntermediateDirectories: true)
        let hash = Data((0..<32).map { UInt8(255 - $0) })
        try hash.write(to: asset.appendingPathComponent("main.hash"))
        cacheRoot = root.appendingPathComponent("cache")
        entry = cacheRoot.appendingPathComponent("26B5091g/\(ProcessInfo.processInfo.processName)/"
            + hash.map { String(format: "%02x", $0) }.joined())
        try fm.createDirectory(at: entry, withIntermediateDirectories: true)
    }
}

/// A log reader that answers `messages` and counts its reads.
private final class ScriptedLog: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0
    let messages: [String]
    init(_ messages: [String]) { self.messages = messages }
    var reads: Int { lock.withLock { count } }
    var reader: CoreAIEngineGuard.LogReader { { _ in self.lock.withLock { self.count += 1 }; return self.messages } }
}

/// The log lines MPSGraph wrote for each refused compile.
private let refusedCompile = [
    "/AppleInternal/.../MPSGraphANEUtils.mm:1157: ANE load failed! Error = <private>",
    "/AppleInternal/.../MPSGraphExecutable.mm:5429: Full compile with ANE as preferred device failed. Falling back to full compile on GPU."]
private let cleanCompile = ["/AppleInternal/.../MPSGraphANEUtils.mm:1096: ANE Compile cache hit for <private>"]

@Suite("Core AI engine guard", .scratchDirectory)
struct CoreAIEngineGuardTests {

@Test("a compile whose log shows an engine refusal is discarded, its entry removed, and refused")
func aRefusedCompileIsNeverUsed() async throws {
    let fixture = try GuardFixture()
    defer { try? FileManager.default.removeItem(at: fixture.root) }
    let log = ScriptedLog(refusedCompile)
    do {
        _ = try await CoreAIEngineGuard.$logReader.withValue(log.reader) {
            try await CoreAIEngineGuard.compile(fixture.asset, cacheRoot: fixture.cacheRoot) { "a GPU program" }
        }
        Issue.record("a refused compile was returned")
    } catch let refusal as CoreAIEngineRefusal {
        #expect(refusal.asset == "encoder.aimodel" && refusal.removedEntries == 1)
        #expect(refusal.evidence.contains("ANE load failed!"))
        #expect(refusal.description.contains("transient"))
    }
    #expect(!FileManager.default.fileExists(atPath: fixture.entry.path))
}

@Test("a clean compile is returned and its entry kept; a load error without a refusal is that error")
func aCleanCompileIsUsed() async throws {
    let fixture = try GuardFixture()
    defer { try? FileManager.default.removeItem(at: fixture.root) }
    let clean = ScriptedLog(cleanCompile)
    let value = try await CoreAIEngineGuard.$logReader.withValue(clean.reader) {
        try await CoreAIEngineGuard.compile(fixture.asset, cacheRoot: fixture.cacheRoot) { "an engine program" }
    }
    #expect(value == "an engine program")
    #expect(FileManager.default.fileExists(atPath: fixture.entry.path))
    struct Broken: Error, Equatable {}
    await #expect(throws: Broken()) {
        try await CoreAIEngineGuard.$logReader.withValue(clean.reader) {
            try await CoreAIEngineGuard.compile(fixture.asset, cacheRoot: fixture.cacheRoot) { () throws -> String in throw Broken() }
        }
    }
    // A load that threw while the engine refused is the refusal, and its entry goes too.
    await #expect(throws: CoreAIEngineRefusal.self) {
        try await CoreAIEngineGuard.$logReader.withValue(ScriptedLog(refusedCompile).reader) {
            try await CoreAIEngineGuard.compile(fixture.asset, cacheRoot: fixture.cacheRoot) { () throws -> String in throw Broken() }
        }
    }
    #expect(!FileManager.default.fileExists(atPath: fixture.entry.path))
}

@Test("a purged specialization is cleared and retried once", arguments: [
    ("Foundation._GenericObjCError", 0, false),
    ("Foundation._GenericObjCError", 0, true),
    ("Foundation._GenericObjCError", 1, true),
    ("com.apple.CoreAI", 0, true),
])
func aPurgedSpecializationIsRetried(domain: String, code: Int, retryThrows: Bool) async throws {
    let fixture = try GuardFixture()
    defer { try? FileManager.default.removeItem(at: fixture.root) }
    let purged = domain == "Foundation._GenericObjCError" && code == 0
    var calls = 0
    do {
        let value = try await CoreAIEngineGuard.$logReader.withValue(ScriptedLog(cleanCompile).reader) {
            try await CoreAIEngineGuard.compile(fixture.asset, cacheRoot: fixture.cacheRoot) {
                calls += 1
                if calls == 1 || retryThrows {
                    throw NSError(domain: domain, code: code, userInfo: ["attempt": calls])
                }
                return "respecialized"
            }
        }
        #expect(purged && !retryThrows)
        #expect(value == "respecialized")
    } catch {
        if purged && retryThrows {
            let nsError = error as NSError
            #expect(nsError.domain == "Foundation._GenericObjCError")
            #expect(nsError.code == 0)
            #expect(nsError.userInfo["attempt"] as? Int == 2)
            #expect(!ModelProcessPolicy.isEngineRefusal(error))
            #expect(!EngineLoadPolicy.isRefusal(error))
        } else if purged {
            Issue.record("expected the retry's value, got \(error)")
        } else {
            let nsError = error as NSError
            #expect(nsError.domain == domain && nsError.code == code)
            #expect(nsError.userInfo["attempt"] as? Int == 1)
        }
    }
    #expect(calls == (purged ? 2 : 1))
    #expect(FileManager.default.fileExists(atPath: fixture.entry.path) == !purged)
}

private struct Other: Error {}

@Test("only the purge signature matches", arguments: [
    (NSError(domain: "Foundation._GenericObjCError", code: 0) as any Error, true),
    (NSError(domain: "Foundation._GenericObjCError", code: 1), false),
    (NSError(domain: "com.apple.CoreAI", code: 0), false),
    (Other(), false),
    (CoreAIEngineRefusal(asset: "encoder.aimodel", evidence: "refused", removedEntries: 0), false),
])
func thePurgeSignature(error: any Error, expected: Bool) {
    #expect(CoreAIEngineGuard.isPurgedSpecialization(error) == expected)
}

@Test("a log that cannot be read is a refusal: the compile is never used unchecked")
func anUnreadableLogRefuses() async throws {
    let fixture = try GuardFixture()
    defer { try? FileManager.default.removeItem(at: fixture.root) }
    struct Unreadable: Error {}
    do {
        _ = try await CoreAIEngineGuard.$logReader.withValue({ _ in throw Unreadable() }) {
            try await CoreAIEngineGuard.compile(fixture.asset, cacheRoot: fixture.cacheRoot) { "unchecked" }
        }
        Issue.record("an unchecked compile was returned")
    } catch let refusal as CoreAIEngineRefusal {
        #expect(refusal.evidence.contains("could not be read"))
    }
}

@Test("the markers are MPSGraph's own words, and nothing else marks a refusal")
func theMarkers() {
    #expect(CoreAIEngineGuard.refusal(in: refusedCompile) == refusedCompile[0])
    #expect(CoreAIEngineGuard.refusal(in: [refusedCompile[1]]) == refusedCompile[1])
    #expect(CoreAIEngineGuard.refusal(in: cleanCompile + ["Delegate init (URL) with resource file:///x"]) == nil)
}

/// The values that switch logging off are refused at once: the canary would not read back under them.
@Test("a log switched off is unreadable at once")
func loggingSwitchedOffValuesAreRefused() {
    for off in ["disable", "DISABLE", "off", "Off"] { #expect(CoreAIEngineGuard.loggingSwitchedOff(off), "\(off)") }
    for live in [nil, "default", "info", "debug"] { #expect(!CoreAIEngineGuard.loggingSwitchedOff(live)) }
}

/// The encoders' load path (`CoreAIEntrypointModel.open`): the engine
/// attempt is guarded, so a refused engine compile is
/// `EncoderError.engineRefused`, whose text says "transient" so the load
/// policy retries it; the GPU and CPU attempts are the fallback and are not
/// guarded (the fixture asset is not a model, so the GPU attempt is a plain
/// load failure, never a refusal).
@Test("an encoder engine compile the engine refused is EncoderError.engineRefused; the fallback units are not guarded")
func anEncoderRefusalIsTyped() async throws {
    let fixture = try GuardFixture()
    defer { try? FileManager.default.removeItem(at: fixture.root) }
    let log = ScriptedLog(refusedCompile)
    do {
        _ = try await CoreAIEngineGuard.$logReader.withValue(log.reader) {
            try await CoreAIEntrypointModel.open(fixture.asset, unit: .neuralEngine, functionPrefix: "", inputNames: ["input_ids"], outputName: "embeddings")
        }
        Issue.record("a refused encoder compile loaded")
    } catch let error as EncoderError {
        guard case .engineRefused(let reason) = error else { Issue.record("expected engineRefused, got \(error)"); return }
        #expect(reason.contains("encoder.aimodel") && EngineLoadPolicy.isTransient(error))
    }
    do {
        _ = try await CoreAIEngineGuard.$logReader.withValue(log.reader) {
            try await CoreAIEntrypointModel.open(fixture.asset, unit: .gpu, functionPrefix: "", inputNames: ["input_ids"], outputName: "embeddings")
        }
        Issue.record("a fixture that is not a model loaded")
    } catch let error as EncoderError {
        guard case .loadFailed = error else { Issue.record("expected loadFailed, got \(error)"); return }
    }
    #expect(log.reads == 1)
}

/// The shipping load sequence (`init`, the policy): the engine attempt is
/// guarded and retried as transient (three tries), then the GPU and CPU
/// attempts, unguarded, fail on the fixture (not a model); three log reads.
@Test("the encoder's load policy guards its three engine tries and not its fallback")
func theEncoderPolicyGuardsOnlyTheEngine() async throws {
    let fixture = try GuardFixture()
    defer { try? FileManager.default.removeItem(at: fixture.root) }
    let log = ScriptedLog(refusedCompile)
    let policy = EngineLoadPolicy(tries: 3, backoff: [], reattemptInterval: .seconds(60),
                                  sleep: { _ in }, now: { ContinuousClock.now })
    await #expect(throws: EncoderError.self) {
        _ = try await CoreAIEngineGuard.$logReader.withValue(log.reader) {
            try await CoreAIEntrypointModel(assetURL: fixture.asset, modelID: "test", functionPrefix: "", inputNames: ["input_ids"],
                outputName: "embeddings", computeUnit: .neuralEngine, policy: policy)
        }
    }
    #expect(log.reads == 3)
}
}
#endif
