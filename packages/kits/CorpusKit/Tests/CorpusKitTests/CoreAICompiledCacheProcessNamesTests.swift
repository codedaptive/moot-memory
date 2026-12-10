#if canImport(Darwin)
// The product's Core AI work runs under three process names: `mootai`, the
// child that runs the fact-extraction and classifier models of the CLI and
// the daemon; and `mootx01` and `mootx01-daemon` themselves, which compile the
// encoders in-process and run the LLMLingua w8a16 load. Their
// compiled-cache entries live under `<cache>/<osversion>/<process>/<hex>`. The
// default process-name list of `CoreAICompiledCache.clear` must reach them,
// and must still leave another program's entries for the same asset alone.

import CorpusKitProviders
import Foundation
import Testing
import CorpusKitTestSupport

@Suite("CoreAICompiledCacheProcessNames", .scratchDirectory)
struct CoreAICompiledCacheProcessNamesTests {
    /// A package holding one `.aimodel` whose `main.hash` is 32 known bytes,
    /// plus the cache root beside it; returns the scratch root, the package,
    /// the cache root and the entry name (lowercase hex of the hash).
    private func seed() throws -> (root: URL, package: URL, cache: URL, hex: String) {
        let fm = FileManager.default
        let root = TestScratch.directory.appendingPathComponent("cache-names-\(UUID().uuidString)")
        let hash = Data((0..<32).map { UInt8($0) })
        let hex = hash.map { String(format: "%02x", $0) }.joined()
        let package = root.appendingPathComponent("package")
        let model = package.appendingPathComponent("member/selector.aimodel")
        try fm.createDirectory(at: model, withIntermediateDirectories: true)
        try hash.write(to: model.appendingPathComponent("main.hash"))
        return (root, package, root.appendingPathComponent("cache"), hex)
    }

    @Test("the default clear removes the mootai entry and nothing of another program")
    func defaultClearReachesMootai() throws {
        let fm = FileManager.default
        let (root, package, cache, hex) = try seed()
        defer { try? fm.removeItem(at: root) }
        let mootai = cache.appendingPathComponent("25A1/mootai/\(hex)")
        let other = cache.appendingPathComponent("25A1/other-program/\(hex)")
        for directory in [mootai, other] { try fm.createDirectory(at: directory, withIntermediateDirectories: true) }

        let removed = try CoreAICompiledCache.clear(package: package, root: cache)

        // Compared by the last three components: the clear enumerates the
        // root, so its URLs carry the resolved temp path (`/private/var`).
        #expect(removed.map { Array($0.pathComponents.suffix(3)) } == [["25A1", "mootai", hex]])
        #expect(!fm.fileExists(atPath: mootai.path))
        #expect(fm.fileExists(atPath: other.path))
    }

    @Test("the product's process names are mootai, the CLI and the daemon")
    func productProcessNamesIncludeMootai() {
        #expect(CoreAICompiledCache.productProcessNames == ["mootai", "mootx01", "mootx01-daemon"])
    }
}
#endif
