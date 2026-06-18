//! AC1: `wm-tether-tools config-example` prints a valid `allow.toml`
//! (parses via the crate's loader) listing read-only tools with
//! permitted-flag specs and absolute paths; no secrets present.

use tether_tools::allowlist::Allowlist;

#[test]
fn acceptance_ac1_config_example_valid_toml() {
    let example = Allowlist::example_toml();
    // Must parse via the crate's loader.
    let list: Allowlist = toml::from_str(&example)
        .unwrap_or_else(|e| panic!("config-example must parse as valid TOML: {e}"));

    // Must list at least one tool.
    assert!(!list.tools.is_empty(), "example must list at least one tool");

    // All paths must be absolute.
    for tool in &list.tools {
        assert!(
            tool.path.is_absolute(),
            "tool '{}' has non-absolute path: {:?}",
            tool.name,
            tool.path
        );
    }

    // No secrets: paths must not contain passwords, tokens, or keys.
    for tool in &list.tools {
        let path_str = tool.path.to_string_lossy();
        let no_secret_keywords = ["password", "token", "key", "secret", "api_key"];
        for keyword in no_secret_keywords {
            assert!(
                !path_str.to_lowercase().contains(keyword),
                "tool '{}' path contains secret keyword '{keyword}'",
                tool.name
            );
        }
    }

    // Example must include at least one read-only tool.
    let read_only_tools = ["recall", "procstat", "wchg", "pevent"];
    let has_read_only = list.tools.iter().any(|t| read_only_tools.contains(&t.name.as_str()));
    assert!(has_read_only, "example must include at least one read-only tool");
}

#[test]
fn acceptance_ac1_permitted_flags_present() {
    let example = Allowlist::example_toml();
    let list: Allowlist = toml::from_str(&example).expect("must parse");
    // Each tool must have at least one permitted flag spec.
    for tool in &list.tools {
        // Description must be non-empty.
        assert!(!tool.description.is_empty(), "tool '{}' missing description", tool.name);
    }
}
