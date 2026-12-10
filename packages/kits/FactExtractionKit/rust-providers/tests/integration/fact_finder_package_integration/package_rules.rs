use fact_extraction_kit::FactFinderMember;
use fact_extraction_kit_providers::gliclass_runtime::{ClassTokenPooling, GliclassRuntimeShape};
use fact_extraction_kit_providers::FactFinderPackage;
use serde_json::Value;

use super::support::{package, package_vector};

#[test]
fn package_validation_has_one_case_per_package_rule() {
    let cases = package_vector()["cases"].as_array().unwrap().clone();
    assert_eq!(cases.len(), 88);
    for name in ["gliclass_schema_version_1", "gliclass_pooling_absent", "gliclass_pooling_unknown", "gliclass_pooling_capitalised",
        "gliclass_pooling_object_first", "gliclass_pooling_object_empty"] {
        assert!(cases.iter().any(|case| case["name"] == name), "missing package rule: {name}");
    }
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let dir = package(case["edits"].as_array().unwrap(), "gliclass-candle");
        let result = FactFinderPackage::load(dir.path(), "gliclass-candle", None);
        if case["valid"] == Value::Bool(true) {
            let package = result.unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(package.span_budget, serde_json::from_value::<usize>(case["span_budget"].clone()).unwrap(), "{name}");
            let lengths: &[usize] = match name {
                "arctic_schema2_two_sizes" | "span_budget_2046" => &[512, 2048],
                "arctic_budget_boundary" => &[102],
                _ => &[512],
            };
            assert_eq!(package.finders[0].variants[1].seeds[0].arctic.as_ref().unwrap().sequence_lengths(), lengths, "{name}");
            assert_eq!(package.finders.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["fact", "factoid"]);
            assert_eq!(package.router.mode.name(), case["mode"].as_str().unwrap(), "{name}");
            assert_eq!(package.router.ceiling, 10);
            assert_eq!(package.quality_level_report(), case["level_report"].as_str().unwrap(), "{name}");
            let seeds: Vec<&str> = package.members().iter().map(|m| m.seed.name.as_str()).collect();
            assert_eq!(seeds, ["fact_gliclass_plain_s42", "fact_arctic_plain_s42", "factoid_gliclass_plain_s42",
                "factoid_gliclass_plain_s43", "factoid_arctic_plain_s42"]);
            let kinds: Vec<FactFinderMember> = package.finders[1].variants.iter().map(|v| v.kind).collect();
            assert_eq!(kinds, [FactFinderMember::Gliclass, FactFinderMember::Arctic]);
            assert_eq!(
                package.finders[1].variants[0].seeds[0].gliclass.as_ref().unwrap().shape(),
                GliclassRuntimeShape { label_capacity: 2, sequence_length: 1088, temperature: 1.25, class_token_pooling: ClassTokenPooling::First }
            );
            assert_eq!(package.finders[1].variants[1].seeds[0].arctic.as_ref().unwrap().temperature, 0.75);
            assert_eq!(package.finders[0].router.trusted["event"], "fact_gliclass_plain");
            // A mapped kind's strong variant is its trusted one; an unmapped kind keeps the config's.
            let age = if package.level_map.is_none() { "factoid_gliclass_plain" } else { "factoid_arctic_plain" };
            assert_eq!(package.finders[1].router.trusted["age"], age);
            assert_eq!(package.finders[1].router.trusted["birthday"], "factoid_gliclass_plain");
            assert_eq!(package.library.templates.keys().collect::<Vec<_>>(), ["age", "birthday", "event", "purchase"]);
            continue;
        }
        let error = case["error"].as_str().unwrap();
        let reason = result.err().unwrap_or_else(|| panic!("{name} was accepted"));
        assert!(reason.contains(error), "{name}: {reason}");
    }
    // A manifest both ports' parsers do not read alike is refused before it is decoded (`json_is_well_formed`):
    // a byte-order mark, a trailing comma, nesting past the shared limit. (The router config is pinned by the
    // manifest's sha, so a damaged one is refused by the pin first; `FactRouterConfig::parse` has its own case.)
    let limit = fact_extraction_kit::JSON_MAXIMUM_NESTING;
    for (file, refusal) in [("selector_manifest.json", "invalid finder package manifest")] {
        let bad = package(&[], "gliclass-candle");
        let path = bad.path().join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        let trimmed = text.trim_end().strip_suffix('}').unwrap().to_string();
        for damaged in [format!("\u{FEFF}{text}"), format!("{trimmed},}}"),
                        format!("{trimmed},\"x\":{}{}}}", "[".repeat(limit), "]".repeat(limit))] {
            std::fs::write(&path, damaged).unwrap();
            assert_eq!(FactFinderPackage::load(bad.path(), "gliclass-candle", None).unwrap_err(), refusal, "{file}");
            // The architecture read every selector path starts from stops it first, with Swift's text.
            assert_eq!(fact_extraction_kit_providers::selector_package::selector_package_architecture(bad.path()).unwrap_err(),
                "selector manifest is not JSON");
        }
        // Text the struct decoder would skip unchecked (an unknown field's bad number) is not well formed either.
        for unknown in [r#","n":01}"#, r#","n":-1e400}"#] {
            std::fs::write(&path, format!("{trimmed}{unknown}")).unwrap();
            assert_eq!(FactFinderPackage::load(bad.path(), "gliclass-candle", None).unwrap_err(), refusal);
        }
        // A repeated architecture would send the ports to different selectors: refused at the read every path starts from.
        std::fs::write(&path, br#"{"architecture":"arctic-cls-multihead-v1","architecture":"kgf-finders-v2"}"#).unwrap();
        assert_eq!(fact_extraction_kit_providers::selector_package::selector_package_architecture(bad.path()).unwrap_err(),
            "selector manifest repeats a key");
    }
    // A seed directory that links out of the package is refused, though its name is a valid id.
    let linked = package(&[], "gliclass-candle");
    let outside = tempfile::tempdir().unwrap();
    std::fs::rename(linked.path().join("fact_arctic_plain_s42"), outside.path().join("member")).unwrap();
    std::os::unix::fs::symlink(outside.path().join("member"), linked.path().join("fact_arctic_plain_s42")).unwrap();
    assert_eq!(FactFinderPackage::load(linked.path(), "gliclass-candle", None).unwrap_err(), "invalid finder members");
    // A Swift (CoreAI) member is not a Rust member.
    let coreai = package(&[], "gliclass-coreai");
    assert_eq!(
        FactFinderPackage::load(coreai.path(), "gliclass-candle", None).unwrap_err(),
        "invalid GLiClass finder member"
    );
}
