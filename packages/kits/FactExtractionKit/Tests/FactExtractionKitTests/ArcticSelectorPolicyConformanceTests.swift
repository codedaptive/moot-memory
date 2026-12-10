import Foundation
import Testing
import FactExtractionKit
import FactExtractionKitProviders

/// The standalone Arctic selector package's routing rule
/// (`ArcticSelectorManifest.findings`): the shared
/// `arctic_selector_policy_v1.json` vector, run by both ports (Rust:
/// `rust-providers/tests/arctic_selector_policy_conformance.rs`), and the
/// manifest's optional policy fields.
@Suite struct ArcticSelectorPolicyConformanceTests {
    @Test("the standalone Arctic list: threshold, top-k, ties by name, variants, list order")
    func policyVector() throws {
        let url = TemplateProjectionConformanceTests.conformance.appendingPathComponent("arctic_selector_policy_v1.json")
        let vector = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
        let cases = try #require(vector["cases"] as? [[String: Any]])
        #expect(cases.count == 10)
        for item in cases {
            let name = try #require(item["name"] as? String)
            let categories = try #require(item["categories"] as? [String: NSNumber]).mapValues(\.doubleValue)
            let variants = try #require(item["variants"] as? [String: [String: NSNumber]]).mapValues { $0.mapValues(\.doubleValue) }
            let threshold = try #require((item["threshold"] as? NSNumber)?.doubleValue)
            let topK = (item["top_k"] as? NSNumber)?.intValue
            let run = { try ArcticSelectorManifest.findings(categories: categories, variants: variants, threshold: threshold, topK: topK) }
            if item["error"] as? Bool == true {
                #expect(throws: FactExtractionError.self, "\(name)") { try run() }
                continue
            }
            let expected = try #require(item["expected"] as? [[String: Any]]).map {
                FactTemplateFinding(template: $0["template"] as! String, variant: $0["variant"] as? String,
                    confidence: ($0["confidence"] as! NSNumber).doubleValue)
            }
            #expect(try run() == expected, "\(name)")
        }
    }

    /// An Arctic package with the v4 `age` template and the given policy fields.
    static func arcticPackage(extra: [String: Any]) throws -> URL {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent("arctic-policy-\(UUID().uuidString)")
        let templates = root.appendingPathComponent("templates")
        try FileManager.default.createDirectory(at: templates, withIntermediateDirectories: true)
        let body = try Data(contentsOf: TemplateProjectionConformanceTests.conformance
            .appendingPathComponent("template_projection_v2_templates/age.json"))
        try body.write(to: templates.appendingPathComponent("age.json"))
        let fileSHA = SelectorTemplatePackageTestHash.sha(String(decoding: body, as: UTF8.self))
        var manifest: [String: Any] = ["schema_version": 1, "architecture": "arctic-cls-multihead-v1",
            "head_order": ["categories"], "heads": ["categories": ["kind": "multilabel", "labels": ["age"]]],
            "template_files_sha256": ["age.json": fileSHA],
            "template_sha256": SelectorTemplatePackageTestHash.sha("age.json\t\(fileSHA)\n"),
            "template_identity_format": "filename-tab-sha256-newline-v1"]
        manifest.merge(extra) { $1 }
        try JSONSerialization.data(withJSONObject: manifest).write(to: root.appendingPathComponent("selector_manifest.json"))
        return root
    }

    @Test("the Arctic manifest's optional threshold and top_k are read and range-checked")
    func arcticPolicyFields() throws {
        for (extra, threshold, topK) in [([String: Any](), nil, nil), (["threshold": 0.4, "top_k": 2], 0.4, 2)] as [([String: Any], Double?, Int?)] {
            let directory = try Self.arcticPackage(extra: extra)
            defer { try? FileManager.default.removeItem(at: directory) }
            let manifest = try ArcticSelectorManifest(directory: directory)
            #expect(manifest.threshold == threshold && manifest.topK == topK)
        }
        for extra in [["threshold": 0.0], ["threshold": 1.0], ["top_k": 0]] as [[String: Any]] {
            let directory = try Self.arcticPackage(extra: extra)
            defer { try? FileManager.default.removeItem(at: directory) }
            #expect(throws: FactExtractionError.invalidRequest("invalid selector package manifest")) {
                try ArcticSelectorManifest(directory: directory)
            }
        }
    }
}
