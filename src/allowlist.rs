//! Allowlist configuration loader.
//!
//! Reads `~/.config/wm-tether-tools/allow.toml` and validates that each entry
//! names a tool with an absolute path and permitted-flag spec.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

/// A single entry in the allowlist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AllowEntry {
    /// Human-readable name for this tool (used in manifest).
    pub name: String,
    /// Absolute path to the binary on the laptop.
    pub path: PathBuf,
    /// Description of what this tool does.
    pub description: String,
    /// Permitted flag prefixes (e.g. `["--since", "--limit", "--format"]`).
    /// An empty list means no flags at all are permitted.
    pub permitted_flags: Vec<String>,
    /// Permitted positional-arg patterns. Each is a regex-free prefix or exact
    /// match. If empty, no positional args are permitted.
    #[serde(default)]
    pub permitted_args: Vec<String>,
}

/// The deserialized allowlist.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Allowlist {
    /// The set of allowed tools.
    pub tools: Vec<AllowEntry>,
}

/// Errors that can arise when loading the allowlist.
#[derive(Debug, Error)]
pub enum AllowlistError {
    /// The config file could not be read.
    #[error("cannot read allowlist at {path}: {source}")]
    Io {
        /// Path to the config file that could not be read.
        path: PathBuf,
        /// Underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The config file is not valid TOML.
    #[error("cannot parse allowlist at {path}: {source}")]
    Parse {
        /// Path to the config file that failed to parse.
        path: PathBuf,
        /// Underlying TOML parse error.
        #[source]
        source: toml::de::Error,
    },
    /// An entry has a non-absolute path.
    #[error("tool '{name}' has a non-absolute path: {path:?}")]
    NonAbsolutePath {
        /// The tool name with the bad path.
        name: String,
        /// The non-absolute path that was rejected.
        path: PathBuf,
    },
}

impl Allowlist {
    /// Load from a TOML file.
    ///
    /// # Errors
    ///
    /// Returns [`AllowlistError`] if the file is missing, unparseable, or
    /// contains a non-absolute path.
    pub fn load(path: &std::path::Path) -> Result<Self, AllowlistError> {
        let contents = std::fs::read_to_string(path).map_err(|source| AllowlistError::Io {
            path: path.to_owned(),
            source,
        })?;
        let list: Self = toml::from_str(&contents).map_err(|source| AllowlistError::Parse {
            path: path.to_owned(),
            source,
        })?;
        for entry in &list.tools {
            if !entry.path.is_absolute() {
                return Err(AllowlistError::NonAbsolutePath {
                    name: entry.name.clone(),
                    path: entry.path.clone(),
                });
            }
        }
        Ok(list)
    }

    /// Return the entry for `name`, or `None` if not allowlisted.
    #[must_use]
    pub fn lookup(&self, name: &str) -> Option<&AllowEntry> {
        self.tools.iter().find(|e| e.name == name)
    }

    /// Return the canonical example allowlist as a TOML string.
    #[must_use]
    pub fn example_toml() -> String {
        r#"# wm-tether-tools allow.toml — starter config (read-only tools first)
#
# Each [[tools]] entry names a tool available on the laptop that can be
# invoked by the work node. Only tools listed here are ever advertised
# or executed. All others are silently denied.

[[tools]]
name        = "recall"
path        = "/home/jsy/.local/bin/recall"
description = "Query the wintermute memory store"
permitted_flags = ["--limit", "--since", "--format", "--json"]
permitted_args  = ["where", "what", "when", "list"]

[[tools]]
name        = "procstat"
path        = "/home/jsy/.local/bin/procstat"
description = "Snapshot process and cgroup stats as JSON"
permitted_flags = ["--json", "--pid"]
permitted_args  = []

[[tools]]
name        = "wchg"
path        = "/home/jsy/.local/bin/wchg"
description = "Filesystem-change delta reporter"
permitted_flags = ["--since", "--json"]
permitted_args  = ["since", "watch"]
"#
        .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_toml_parses() {
        let example = Allowlist::example_toml();
        let list: Allowlist = toml::from_str(&example).expect("example TOML must parse");
        assert_eq!(list.tools.len(), 3, "example must have 3 entries");
        for entry in &list.tools {
            assert!(entry.path.is_absolute(), "all paths must be absolute");
        }
    }

    #[test]
    fn lookup_present() {
        let example = Allowlist::example_toml();
        let list: Allowlist = toml::from_str(&example).expect("must parse");
        assert!(list.lookup("recall").is_some());
    }

    #[test]
    fn lookup_absent_returns_none() {
        let example = Allowlist::example_toml();
        let list: Allowlist = toml::from_str(&example).expect("must parse");
        assert!(list.lookup("rm").is_none());
    }

    #[test]
    fn load_rejects_relative_path() {
        let tmp = tempfile::NamedTempFile::new().expect("tempfile");
        std::fs::write(
            tmp.path(),
            "[[tools]]\nname = \"bad\"\npath = \"bin/bad\"\ndescription = \"x\"\npermitted_flags = []\n",
        )
        .expect("write");
        let err = Allowlist::load(tmp.path()).expect_err("must fail");
        assert!(
            matches!(err, AllowlistError::NonAbsolutePath { .. }),
            "got: {err}"
        );
    }
}
