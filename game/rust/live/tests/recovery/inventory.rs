//! The reviewed evidence level is per instruction. A new isolated
//! probe cannot replace an interrupted match or an entire decision history.
use super::{CASES, FIXTURES, Value, id};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Ord, PartialOrd, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Level {
    Settlement,
    Isolated,
    Match,
    History,
}

#[test]
fn every_recorded_instruction_keeps_its_strongest_recovery_evidence() {
    use Level::*;
    let cases = CASES.as_array().unwrap();
    assert_eq!(cases.len(), FIXTURES.len());
    let mut actual = BTreeMap::<_, BTreeMap<&str, Level>>::new();
    let mut lines = Vec::new();
    for case in cases {
        let expected = &case["expected"];
        let level = if let Some(line) = expected["line"].as_str() {
            lines.push(line);
            History
        } else if expected["covered"].is_array() {
            Match
        } else if expected.get("settled").is_some() {
            Settlement
        } else {
            Isolated
        };
        let evidence = expected.get("covered").unwrap_or(&case["ids"]);
        for key in evidence.as_array().unwrap() {
            let key = key.as_str().unwrap();
            let key = key.strip_prefix("settle:").unwrap_or(key);
            let (family, name) = if key.contains('/') {
                ("decisions", key)
            } else if let Some(mechanic) = key.strip_prefix('@') {
                ("mechanics", mechanic)
            } else {
                ("abilities", key)
            };
            actual
                .entry(family)
                .or_default()
                .entry(name)
                .and_modify(|old| *old = (*old).max(level))
                .or_insert(level);
        }
    }
    let reviewed: Value =
        serde_json::from_str(include_str!("../../../../tests/recovery/coverage.json")).unwrap();
    for family in ["decisions", "abilities", "mechanics"] {
        let entries = &actual[family];
        let baseline = reviewed[family].as_object().unwrap();
        assert_eq!(entries.len(), baseline.len(), "{family}");
        for (key, level) in entries {
            assert_eq!(baseline[*key], serde_json::json!(level), "{family}/{key}");
        }
    }
    assert_eq!(serde_json::to_value(&actual).unwrap(), reviewed);
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            "installs",
            "psi",
            "smc",
            "trace",
            "tributary",
            "tyr",
            "warehouse"
        ]
    );
    for name in [
        "tyr",
        "tributary",
        "self_modifying_code",
        "humanoid_resources",
    ] {
        assert_eq!(actual["abilities"][name], History, "{name}");
    }
    for name in ["psi", "trace", "encounter", "subroutine"] {
        assert_eq!(actual["mechanics"][name], History, "{name}");
    }
    for (&name, level) in &actual["decisions"] {
        if name.starts_with("@ice/trash-runner-card/") {
            assert!(*level >= Match, "{name}");
        }
    }
    for (&name, level) in &actual["abilities"] {
        assert_ne!(*level, Isolated, "{name}");
        let print = id(name).unwrap_or_else(|_| panic!("unregistered print {name}"));
        assert!(trace7_rules::definition(print).is_some(), "{name}");
    }
    for (&name, level) in &actual["mechanics"] {
        assert_ne!(name, "phase-analysis");
        if name != "extraction" {
            assert_ne!(*level, Isolated, "{name}");
        }
    }
}
