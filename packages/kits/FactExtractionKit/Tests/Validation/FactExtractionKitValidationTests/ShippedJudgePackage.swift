import FactExtractionKitProviders
import Foundation

/// One shipped judge package named by the validation inputs:
/// `MOOT_JUDGE_SHIP_DIR` (the folder holding the package folders) and
/// `MOOT_JUDGE_TEST_SET` (the test.jsonl file).
struct ShippedJudgePackage {
    /// The package's folder: the ship folder joined with its name.
    let directory: URL
    /// The test set file `MOOT_JUDGE_TEST_SET` names.
    let testSetURL: URL
    /// The package, loaded with the manifest's `template_sha256`.
    let package: FactJudgePackage

    /// Loads package `name` from the ship folder.
    ///
    /// - Returns: nil, after printing which variable, when either input is
    ///   unset or empty: the run skips.
    /// - Throws: when the manifest cannot be read or the package does not load.
    static func load(name: String) throws -> ShippedJudgePackage? {
        let environment = ProcessInfo.processInfo.environment
        for variable in ["MOOT_JUDGE_SHIP_DIR", "MOOT_JUDGE_TEST_SET"] where environment[variable, default: ""].isEmpty {
            print("\(name): \(variable) is unset or empty; validation skipped")
            return nil
        }
        struct Manifest: Decodable {
            let templateSHA256: String
            enum CodingKeys: String, CodingKey { case templateSHA256 = "template_sha256" }
        }
        let directory = URL(fileURLWithPath: environment["MOOT_JUDGE_SHIP_DIR", default: ""]).appendingPathComponent(name)
        let manifestURL = directory.appendingPathComponent(FactJudgePackage.manifestName)
        let manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: manifestURL))
        return ShippedJudgePackage(
            directory: directory,
            testSetURL: URL(fileURLWithPath: environment["MOOT_JUDGE_TEST_SET", default: ""]),
            package: try FactJudgePackage(directory: directory, templateSHA256: manifest.templateSHA256))
    }
}
