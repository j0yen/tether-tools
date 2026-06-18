//! AC2: A `wm.fleet.tools.manifest` request replies with exactly the
//! allowlisted tools — a tool absent from `allow.toml` does not appear
//! (deny-by-default, via the responder logic).

use tether_tools::allowlist::{AllowEntry, Allowlist};
use tether_tools::responder::build_manifest;
use std::path::PathBuf;

fn make_allowlist(names: &[&str]) -> Allowlist {
    Allowlist {
        tools: names
            .iter()
            .map(|&name| AllowEntry {
                name: name.to_owned(),
                path: PathBuf::from(format!("/usr/bin/{name}")),
                description: format!("{name} tool"),
                permitted_flags: vec!["--json".to_owned()],
                permitted_args: vec![],
            })
            .collect(),
    }
}

#[test]
fn acceptance_ac2_manifest_contains_only_allowlisted_tools() {
    let al = make_allowlist(&["recall", "procstat"]);
    let manifest = build_manifest("laptop", &al);

    assert_eq!(manifest.tools.len(), 2, "exactly 2 tools in manifest");
    let names: Vec<&str> = manifest.tools.iter().map(|t| t.name.as_str()).collect();
    assert!(names.contains(&"recall"), "recall must be present");
    assert!(names.contains(&"procstat"), "procstat must be present");
}

#[test]
fn acceptance_ac2_absent_tool_not_in_manifest() {
    let al = make_allowlist(&["recall"]);
    let manifest = build_manifest("laptop", &al);

    // "rm", "curl", "sh" must never appear.
    for dangerous in ["rm", "curl", "sh", "bash", "wget"] {
        assert!(
            manifest.tools.iter().all(|t| t.name != dangerous),
            "'{dangerous}' must not appear in manifest"
        );
    }
}

#[test]
fn acceptance_ac2_empty_allowlist_produces_empty_manifest() {
    let al = make_allowlist(&[]);
    let manifest = build_manifest("laptop", &al);
    assert!(manifest.tools.is_empty(), "empty allowlist -> empty manifest");
}

#[test]
fn acceptance_ac2_manifest_includes_permitted_flag_specs() {
    let al = make_allowlist(&["recall"]);
    let manifest = build_manifest("laptop", &al);
    let recall = manifest
        .tools
        .iter()
        .find(|t| t.name == "recall")
        .expect("recall must be in manifest");
    assert!(!recall.permitted_flags.is_empty(), "manifest must expose permitted_flags");
}
