// Past 150 lines: the loading initializer sits in the type's body so Swift synthesizes no memberwise initializer.
import CryptoKit
import FactExtractionKit
import Foundation
import ModelRuntimeKit

/// A judge package: the directory `fact_extraction.judge_package` names.
/// `judge_manifest.json` states the judge and pins every other file, and the
/// package is valid only when every rule below holds; an invalid package
/// leaves fact extraction off, as an invalid selector package does.
/// Rust twin: `fact_extraction_kit_providers::fact_judge_package`.
///
/// Manifest rules:
/// - `schema_version` is 2 (contract 2.0.0 C17): the judge only scores, so a
///   version 1 manifest, whose keep/discard `threshold` has no meaning here,
///   is refused rather than read with that threshold ignored;
/// - `architecture` names a supported judge: `stub-judge-v1` (the test-only
///   table judge), `bonsai-heads-v1` or `bonsai-lora-v1`
///   (`CoreAIBonsaiHeadsJudge.swift`, `CoreAIBonsaiLoRAJudge.swift`),
///   or `cross-encoder-judge-v1` or `cross-encoder-judge-v2`
///   (`CrossEncoderJudge.swift`);
/// - `runtime` names the runtime the package's model files are for: `coreai`
///   (this port), `candle` or `onnx` (Rust). A model judge's package is valid
///   only for `coreai` here, and a `candle` or `onnx` one is refused by name;
///   the stub has no model files, so its manifest carries no `runtime` (and no
///   `files` or `max_tokens`). The runtime is checked before the prompt format;
/// - `prompt_format` is a non-empty format id; for a model judge it must be
///   that judge's own rendering on `coreai` (`bonsai-heads-claim-v1`,
///   `bonsai-lora-chat-v1`, `cross-encoder-nli-chunkmax-v1` for
///   `cross-encoder-judge-v1`, `cross-encoder-nli-chunkmax-v2` for
///   `cross-encoder-judge-v2`), the stub ignores it;
/// - `template_sha256` equals the selector package's library digest, so the
///   judge and the selector agree on the templates;
/// - `files` maps each role the judge reads to a package-relative path, with
///   exactly the judge's roles (Core AI `bonsai-heads-v1`: `base` and `heads`
///   assets, `tokenizer`; `bonsai-lora-v1`: `base` asset, `adapter` and
///   `answer_rows` safetensors, `tokenizer`; `cross-encoder-judge-v1` and
///   `-v2`: `model` asset, `tokenizer`). A path is `/`-separated with no
///   empty, `.` or `..` component. An asset role names a directory (a
///   `.aimodel`) holding at least one pinned file; any other role names a
///   pinned file;
/// - `max_tokens` (model judges only) is the longest judge text the package's
///   model takes, in 1...2047: the Core AI asset's fixed token-id length
///   (`input_ids`; for `-v2`, the longest rung's `input_ids`, or `input_hi` and
///   `input_lo` on an fp16 asset; checked when the asset compiles), which the candle package states too,
///   so both ports refuse the same texts (`BonsaiJudgeText.lengthRefusal`,
///   `CrossEncoderJudgeText.lengthRefusal`);
/// - `files_sha256` names exactly the package's other regular files (paths
///   relative to the package, `/`-separated; the manifest itself excluded)
///   with each file's lowercase SHA-256. A symbolic link or any other
///   non-regular entry refuses the package. Files are hashed as streams, so a
///   model file is never read into memory whole;
/// - `cross-encoder-judge-v2` also requires `scores_columns`, `labels`,
///   `support_index`, `rungs` and `asset_sha256` (`CrossEncoderV2Manifest`);
/// - `default_switch` and `default_cut` are optional (`FactJudgeDefaults`):
///   `on` or `off`, and a JSON number in 0...1;
/// - `start_chip` is optional and read for every model judge, before the
///   package's files are verified (`FactJudgeStartChip`): `gpu`,
///   `neural_engine` or `cpu`, absent meaning `neural_engine`; any other value
///   is refused with "judge manifest start_chip must be gpu, neural_engine or
///   cpu". The Core AI cross-encoder loads prefer that unit on their compute
///   ladder (a process that starts the cross-encoder judge GPU-first moves a
///   `neural_engine` preference to the GPU); the Bonsai judges check it but
///   load on their own unit; the stub does not read it;
/// - the manifest is well formed for both ports' parsers
///   (`FactJSONKeys.wellFormed`) and repeats no key (`FactJSONKeys`), since it
///   carries switch data both ports must read alike.
///
/// The package validates every rule, reads and checks the tokenizer and a
/// LoRA judge's safetensors files when it loads; the Core AI assets compile on
/// the judge's first call, once per activation (`BonsaiModelLoad`), because the
/// load is asynchronous and this initializer, like its callers, is not.
public struct FactJudgePackage: Sendable {
    /// The manifest's filename in the package directory.
    public static let manifestName = "judge_manifest.json"
    /// The test-only table judge's architecture id.
    public static let stubArchitecture = "stub-judge-v1"
    /// The Ternary Bonsai judge with CLM-style heads on a frozen base.
    public static let bonsaiHeadsArchitecture = "bonsai-heads-v1"
    /// The Ternary Bonsai judge with a LoRA adapter applied at run time.
    public static let bonsaiLoRAArchitecture = "bonsai-lora-v1"
    /// The NLI cross-encoder judge, its P(true) the maximum over premise chunks.
    public static let crossEncoderArchitecture = "cross-encoder-judge-v1"
    /// The NLI cross-encoder judge whose asset has one function pair per rung
    /// and returns raw scores, softmaxed on the host (`CrossEncoderV2Manifest`).
    public static let crossEncoderV2Architecture = "cross-encoder-judge-v2"
    /// The runtime this port runs a model judge on.
    public static let coreAIRuntime = "coreai"
    /// The Rust port's Bonsai runtime; a package for it is refused here by name.
    public static let candleRuntime = "candle"
    /// The Rust port's cross-encoder runtime; a package for it is refused here by name.
    public static let onnxRuntime = "onnx"
    /// The manifest schema this loader reads.
    public static let schemaVersion = 2

    public let architecture: String
    /// `coreai` for a model judge's package, nil for the stub.
    public let runtime: String?
    public let promptFormat: String
    public let templateSHA256: String
    /// SHA-256 of the manifest bytes. It covers the architecture, the
    /// template digest and every file hash, so the activation folds it into the
    /// extractor's execution identity: changing the judge re-extracts.
    public let identity: String
    /// The package directory.
    public let directory: URL
    /// Package-relative path → SHA-256 of every file but the manifest, as the
    /// manifest pins them and this package verified them.
    public let filesSHA256: [String: String]
    /// The judge, built when the package is read. A model judge's Core AI
    /// assets compile on its first call, so an uncalled judge holds no model.
    public let judge: any FactJudge
    /// The manifest's `default_switch` and `default_cut`.
    public let defaults: FactJudgeDefaults
    /// Builds a judge over the package's validated files, as `judge` was.
    let make: @Sendable () throws -> any FactJudge

    /// A new judge over the package's validated files: the files it reads to
    /// be built (tokenizer, adapter, answer rows) are hashed again before it is
    /// built, and every pinned file again before its model compiles
    /// (`VerifiedFactJudge`). The runtime's backend builds one per load, so a
    /// judge unloaded when idle loads afresh, and is checked afresh
    /// (`FactJudgeBackendRegistry`).
    ///
    /// - Throws: `FactExtractionError.invalidRequest("judge package files
    ///   changed before the model loaded")` when a file the build reads differs
    ///   from its pin.
    public func freshJudge() throws -> any FactJudge { try make() }

    /// A model judge's own `prompt_format` on `coreai`, the one runtime this
    /// port admits (Rust's `cross-encoder-judge-v1` on `onnx` renders v2).
    private static func ownPromptFormat(_ architecture: String) -> String {
        switch architecture {
        case bonsaiHeadsArchitecture: BonsaiJudgeText.headsPromptFormat
        case crossEncoderArchitecture: CrossEncoderPromptFormat.chunkmaxV1.rawValue
        case crossEncoderV2Architecture: CrossEncoderPromptFormat.chunkmaxV2.rawValue
        default: BonsaiJudgeText.loraPromptFormat
        }
    }

    /// Loads and validates the package at `directory` against the selector
    /// library digest `expectedTemplateSHA256`.
    ///
    /// - Throws: `FactExtractionError.invalidRequest` when any manifest or
    ///   file rule is broken, the stub's table is invalid, or a model judge's
    ///   tokenizer or a LoRA judge's safetensors file is invalid.
    public init(directory: URL, templateSHA256 expectedTemplateSHA256: String) throws {
        let bytes: Data
        do { bytes = try Data(contentsOf: directory.appendingPathComponent(Self.manifestName)) }
        catch { throw FactExtractionError.invalidRequest("judge manifest is unreadable") }
        // First, as activation reads it: well formed for both parsers, no repeated key, valid defaults
        // (`FactJudgeDefaults`), so every refusal names the same rule in both ports whatever else is wrong.
        let defaults = try FactJudgeDefaults.fromManifest(bytes)
        // `JSONDecoder` reads an integral float (`2.0`, `1024.0`) into `Int`;
        // serde (Rust) refuses it, so both ports accept only integer literals.
        guard let manifest = try? JSONDecoder().decode(Manifest.self, from: bytes),
              JSONIntegerLiteral.keysAreIntegerLiterals(bytes, keys: ["schema_version", "max_tokens"]) else {
            throw FactExtractionError.invalidRequest("judge manifest is invalid")
        }
        guard manifest.schema_version == Self.schemaVersion else { throw FactExtractionError.invalidRequest("unsupported judge manifest schema_version") }
        let model: Bool
        switch manifest.architecture {
        case Self.stubArchitecture: model = false
        case Self.bonsaiHeadsArchitecture, Self.bonsaiLoRAArchitecture, Self.crossEncoderArchitecture,
             Self.crossEncoderV2Architecture: model = true
        default: throw FactExtractionError.invalidRequest("unsupported judge architecture")
        }
        if model {
            switch manifest.runtime {
            case Self.coreAIRuntime?: break
            case Self.candleRuntime?: throw FactExtractionError.invalidRequest("judge package is for the candle runtime; this port runs coreai")
            case Self.onnxRuntime?: throw FactExtractionError.invalidRequest("judge package is for the onnx runtime; this port runs coreai")
            case .some: throw FactExtractionError.invalidRequest("unsupported judge runtime")
            case nil: throw FactExtractionError.invalidRequest("judge package names no runtime")
            }
        } else if manifest.runtime != nil || manifest.files != nil || manifest.max_tokens != nil {
            throw FactExtractionError.invalidRequest("the stub judge takes no runtime, files or max_tokens")
        }
        guard !manifest.prompt_format.isEmpty else { throw FactExtractionError.invalidRequest("judge prompt_format is empty") }
        if model, manifest.prompt_format != Self.ownPromptFormat(manifest.architecture) {
            throw FactExtractionError.invalidRequest("judge prompt_format is not the architecture's own")
        }
        var maxTokens: Int?
        if model {
            guard let value = manifest.max_tokens else { throw FactExtractionError.invalidRequest("judge package names no max_tokens") }
            guard (1...BonsaiJudgeText.tokenCap).contains(value) else { throw FactExtractionError.invalidRequest("judge max_tokens is outside 1...2047") }
            maxTokens = value
        }
        guard manifest.template_sha256 == expectedTemplateSHA256 else {
            throw FactExtractionError.invalidRequest("judge template_sha256 differs from the selector library digest")
        }
        let files = model ? try Self.checkRoles(manifest) : nil
        let startChip = model ? try FactJudgeStartChip.preferredUnit(manifest: bytes) : .neuralEngine
        var crossEncoder: CrossEncoderV2Manifest?
        if let files, let maxTokens, manifest.architecture == Self.crossEncoderV2Architecture {
            crossEncoder = try CrossEncoderV2Manifest(bytes, maxTokens: maxTokens, files: files, filesSHA256: manifest.files_sha256)
        }
        try Self.verifyFiles(directory: directory, filesSHA256: manifest.files_sha256)
        architecture = manifest.architecture
        runtime = manifest.runtime
        promptFormat = manifest.prompt_format
        templateSHA256 = manifest.template_sha256
        identity = SelectorTemplatePackage.sha256(bytes)
        self.defaults = defaults
        self.directory = directory
        filesSHA256 = manifest.files_sha256
        if let files {
            let filesSHA256 = manifest.files_sha256, architecture = manifest.architecture, maxTokens = maxTokens!, crossEncoder = crossEncoder,
                startChip = startChip
            // A judge is built long after the files were hashed above (a reload
            // after an idle unload builds a new one), and its two reads come at
            // two times. Building it reads the file roles (the tokenizer, and a
            // LoRA judge's adapter and answer rows), so those are hashed again
            // just before it is built; its first call compiles the asset roles,
            // so the wrapper hashes every pinned file again just before that
            // compile. A file changed after the package was read is never read
            // into a judge. Only the small file roles are hashed twice per load,
            // never the model assets.
            let fileRoles = Self.coreAIRoles(architecture).filter { !$0.value }.keys.compactMap { files[$0] }
            make = {
                do { try Self.verifyPinnedFiles(directory: directory, paths: fileRoles, filesSHA256: filesSHA256) }
                catch { throw FactExtractionError.invalidRequest("judge package files changed before the model loaded") }
                return VerifiedFactJudge(try Self.modelJudge(directory: directory, architecture: architecture, files: files,
                                                             maxTokens: maxTokens, crossEncoder: crossEncoder,
                                                             startChip: startChip)) {
                    try Self.verifyFiles(directory: directory, filesSHA256: filesSHA256)
                }
            }
        } else {
            let table: Data
            do { table = try Data(contentsOf: directory.appendingPathComponent(StubFactJudge.tableName)) }
            catch { throw FactExtractionError.invalidRequest("stub judge table is unreadable") }
            let stub = try StubFactJudge(tableData: table)
            make = { stub }
        }
        judge = try make()
    }

    struct Manifest: Decodable {
        let schema_version: Int
        let architecture: String
        let prompt_format: String
        let template_sha256: String
        let files_sha256: [String: String]
        let runtime: String?
        let files: [String: String]?
        let max_tokens: Int?
    }
}
