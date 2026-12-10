#if canImport(Darwin)
import Darwin
import Foundation

/// Core AI's compiled-model cache, as far as the product needs it. Core AI keeps a Neural Engine model it compiled as a precompiled
/// graph with no original module, one entry per asset per process name:
/// `<user Caches>/coreai-cache/<kern.osversion>/<process name>/<hex of the
/// asset's main.hash>`, where `main.hash` (32 bytes, SHA-256 of `main.mlirb`)
/// sits in the `.aimodel` directory. An entry the engine later refuses aborts
/// the process that loads it, and it is reused rather than rebuilt, so
/// `mootx01 models install` and `mootx01 upgrade` remove the entries of every
/// asset of an installed finder or judge package: the next load compiles the
/// asset afresh. Only those entries are removed, under every OS-version
/// directory, for the product's process names only; nothing else in the
/// cache is touched. The same rule clears one package's entries when a
/// `mootai` child dies on it (`ProcessModelRuntime.clearCompiledCache`), when a
/// launch finds a load sentinel a crashed in-process LLMLingua w8a16 load left
/// (`CoreAILoadSentinel`), and one asset's entry when its compile met a Neural
/// Engine refusal or a purged specialization (`CoreAIEngineGuard`). Here, in CorpusKitProviders, because
/// the engine guard every Core AI load runs through needs it; the app adds the
/// descriptor form (`entryNames(descriptor:)`). Apple-only: it wraps the Core AI runtime.
public enum CoreAICompiledCache {
    /// The process names the product's Core AI work runs under: `mootai`, the
    /// child that runs the fact-extraction and classifier models of the CLI
    /// and the daemon; and `mootx01` and `mootx01-daemon` themselves, which
    /// compile the encoders in-process and run the LLMLingua w8a16 load. Another
    /// program's entries for the same asset are its own.
    public static let productProcessNames = ["mootai", "mootx01", "mootx01-daemon"]

    /// The cache's root for this user (`CFFIXED_USER_HOME` moves it, as it
    /// moves Core AI's).
    public static var defaultRoot: URL {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("coreai-cache", isDirectory: true)
    }

    /// What the cache clear could not do: a directory it could not read. A
    /// clear that cannot look must not report that it found nothing.
    public struct ClearError: LocalizedError, CustomStringConvertible {
        public let description: String
        /// The text an install refusal names (`localizedDescription`).
        public var errorDescription: String? { description }
    }

    /// The entry names of every Core AI asset under `package`: the lowercase
    /// hex of each `<asset>.aimodel/main.hash`. A `main.hash` that is not 32
    /// bytes names no entry Core AI would key, so it adds none.
    ///
    /// - Throws: `ClearError` for a directory of the package that cannot be read.
    public static func entryNames(inPackage package: URL) throws -> [String] {
        var unreadable: URL?
        guard let walk = FileManager.default.enumerator(at: package, includingPropertiesForKeys: [.isRegularFileKey],
            options: [], errorHandler: { url, _ in unreadable = url; return false }) else {
            throw ClearError(description: "cannot walk \(package.path)")
        }
        var names: [String] = []
        for case let file as URL in walk where isMainHash(file) {
            if let name = try entryName(hashFile: file) { names.append(name) }
        }
        if let unreadable { throw ClearError(description: "cannot read \(unreadable.path)") }
        return names.sorted()
    }

    /// Whether `name` can be an entry name: 64 lowercase hex digits, the form
    /// `entryNames` gives, so a name read back from disk can never be a path.
    public static func isEntryName(_ name: String) -> Bool {
        name.utf8.count == 64 && name.utf8.allSatisfy { (0x30...0x39).contains($0) || (0x61...0x66).contains($0) }
    }

    /// Whether `name` can be a process directory's name: one path component,
    /// not empty, `.` or `..`, with no `/` and no NUL.
    public static func isProcessName(_ name: String) -> Bool {
        !name.isEmpty && name != "." && name != ".." && !name.contains("/") && !name.contains("\u{0}")
    }

    /// Whether `file` is a `main.hash` directly inside an `.aimodel` directory.
    public static func isMainHash(_ file: URL) -> Bool {
        file.lastPathComponent == "main.hash" && file.deletingLastPathComponent().pathExtension == "aimodel"
    }

    /// The entry name a `main.hash` gives, nil when it is not 32 bytes.
    public static func entryName(hashFile file: URL) throws -> String? {
        let hash: Data
        do { hash = try Data(contentsOf: file) }
        catch { throw ClearError(description: "cannot read \(file.path): \(error.localizedDescription)") }
        guard hash.count == 32 else { return nil }
        return hash.map { String(format: "%02x", $0) }.joined()
    }
}
#endif
