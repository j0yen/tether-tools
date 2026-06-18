//! Wire message types for the `wm.fleet.tools.*` NATS subjects.
//!
//! All messages are JSON-serialized with serde.

use serde::{Deserialize, Serialize};

/// A manifest entry: one tool the responder is advertising.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ManifestEntry {
    /// Tool name (matches `allow.toml` `name`).
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// Permitted flag prefixes for invocation.
    pub permitted_flags: Vec<String>,
    /// Permitted positional args for invocation.
    pub permitted_args: Vec<String>,
}

/// Response to a `wm.fleet.tools.manifest` request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestResponse {
    /// The schema version.
    pub schema: String,
    /// The node ID of the responder.
    pub node: String,
    /// Advertised tools.
    pub tools: Vec<ManifestEntry>,
}

impl ManifestResponse {
    /// Construct a new manifest response for the given node and tool list.
    #[must_use]
    pub fn new(node: impl Into<String>, tools: Vec<ManifestEntry>) -> Self {
        Self {
            schema: "tether-tools.manifest.v1".to_owned(),
            node: node.into(),
            tools,
        }
    }
}

/// A request to invoke a tool remotely.
///
/// Published to `wm.fleet.tools.invoke`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvokeRequest {
    /// Unique request ID (UUID or monotonic counter string).
    pub req_id: String,
    /// Node ID of the requester.
    pub node: String,
    /// Tool name to invoke.
    pub tool: String,
    /// Arguments (must pass sanitization on the responder side).
    pub args: Vec<String>,
    /// Timeout for the invocation in milliseconds.
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

fn default_timeout_ms() -> u64 {
    10_000
}

/// Response to an invoke request.
///
/// Published to `wm.fleet.tools.result.<req_id>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvokeResponse {
    /// The schema version.
    pub schema: String,
    /// Echoed `req_id`.
    pub req_id: String,
    /// Whether the invocation succeeded (tool ran, regardless of exit code).
    pub ok: bool,
    /// If `ok` is false, a human-readable error message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Captured stdout (size-capped to `STDOUT_CAP_BYTES`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stdout: Option<String>,
    /// Exit code of the process.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Whether stdout was truncated due to the size cap.
    pub truncated: bool,
    /// Wall-clock duration of the invocation in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

impl InvokeResponse {
    /// Maximum size of stdout in bytes before truncation.
    pub const STDOUT_CAP_BYTES: usize = 64 * 1024; // 64 KiB

    /// Construct an error response.
    #[must_use]
    pub fn error(req_id: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            schema: "tether-tools.result.v1".to_owned(),
            req_id: req_id.into(),
            ok: false,
            error: Some(message.into()),
            stdout: None,
            exit_code: None,
            truncated: false,
            duration_ms: None,
        }
    }

    /// Construct a success response with captured output.
    #[must_use]
    pub fn success(
        req_id: impl Into<String>,
        stdout_raw: Vec<u8>,
        exit_code: i32,
        duration_ms: u64,
    ) -> Self {
        let truncated = stdout_raw.len() > Self::STDOUT_CAP_BYTES;
        let capped = if truncated {
            &stdout_raw[..Self::STDOUT_CAP_BYTES]
        } else {
            &stdout_raw
        };
        // Lossy-convert: the remote tool may produce non-UTF-8; we preserve
        // printable content and replace bad bytes.
        let stdout = String::from_utf8_lossy(capped).into_owned();
        Self {
            schema: "tether-tools.result.v1".to_owned(),
            req_id: req_id.into(),
            ok: true,
            error: None,
            stdout: Some(stdout),
            exit_code: Some(exit_code),
            truncated,
            duration_ms: Some(duration_ms),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_response_caps_stdout() {
        let big: Vec<u8> = vec![b'x'; InvokeResponse::STDOUT_CAP_BYTES + 100];
        let resp = InvokeResponse::success("r1", big, 0, 10);
        assert!(resp.truncated, "must be truncated");
        let out = resp.stdout.expect("stdout present");
        assert_eq!(out.len(), InvokeResponse::STDOUT_CAP_BYTES);
    }

    #[test]
    fn success_response_no_cap_when_small() {
        let small = b"hello".to_vec();
        let resp = InvokeResponse::success("r2", small, 0, 5);
        assert!(!resp.truncated);
        assert_eq!(resp.stdout.as_deref(), Some("hello"));
    }

    #[test]
    fn error_response_has_ok_false() {
        let resp = InvokeResponse::error("r3", "tool not found");
        assert!(!resp.ok);
        assert!(resp.error.is_some());
        assert!(resp.stdout.is_none());
    }

    #[test]
    fn manifest_round_trips() {
        let m = ManifestResponse::new(
            "laptop",
            vec![ManifestEntry {
                name: "recall".to_owned(),
                description: "memory".to_owned(),
                permitted_flags: vec!["--json".to_owned()],
                permitted_args: vec!["where".to_owned()],
            }],
        );
        let json = serde_json::to_string(&m).expect("serialize");
        let m2: ManifestResponse = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(m2.tools.len(), 1);
        assert_eq!(m2.tools[0].name, "recall");
    }
}
