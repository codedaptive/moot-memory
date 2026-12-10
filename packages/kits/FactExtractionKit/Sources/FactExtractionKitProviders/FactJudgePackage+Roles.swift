import CryptoKit
import FactExtractionKit
import Foundation
import ModelRuntimeKit

extension FactJudgePackage {
    /// The roles a Core AI model judge's `files` must name, exactly; true
    /// for an asset role (a directory).
    static func coreAIRoles(_ architecture: String) -> [String: Bool] {
        switch architecture {
        case bonsaiHeadsArchitecture: ["base": true, "heads": true, "tokenizer": false]
        case crossEncoderArchitecture, crossEncoderV2Architecture: ["model": true, "tokenizer": false]
        default: ["base": true, "adapter": false, "answer_rows": false, "tokenizer": false]
        }
    }

    /// A package-relative path: `/`-separated, with no empty, `.` or `..`
    /// component (so no leading `/`), and no `\`.
    static func isPackagePath(_ path: String) -> Bool {
        !path.contains("\\") && path.split(separator: "/", omittingEmptySubsequences: false).allSatisfy { !$0.isEmpty && $0 != "." && $0 != ".." }
    }

    /// `files` names exactly the judge's roles, each a valid path: an asset
    /// role a directory holding at least one pinned file (and not itself a
    /// pinned file), any other role a pinned file.
    static func checkRoles(_ manifest: Manifest) throws -> [String: String] {
        guard let files = manifest.files else { throw FactExtractionError.invalidRequest("judge package names no files") }
        let roles = coreAIRoles(manifest.architecture)
        guard Set(files.keys) == Set(roles.keys) else { throw FactExtractionError.invalidRequest("judge files name the wrong roles") }
        for (role, path) in files {
            guard isPackagePath(path) else { throw FactExtractionError.invalidRequest("judge files name an invalid path") }
            let pinned = roles[role]!
                ? manifest.files_sha256[path] == nil && manifest.files_sha256.keys.contains { $0.hasPrefix(path + "/") }
                : manifest.files_sha256[path] != nil
            guard pinned else { throw FactExtractionError.invalidRequest("judge files name a file files_sha256 does not pin") }
        }
        return files
    }
}
