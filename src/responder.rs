//! Responder logic — handles manifest and invoke requests.
//!
//! This module does not contain any I/O or NATS plumbing; it operates on plain
//! Rust types so it can be tested without a bus connection.

use crate::allowlist::Allowlist;
use crate::invoke::{run_invoke, Invoker};
use crate::messages::{InvokeRequest, InvokeResponse, ManifestEntry, ManifestResponse};
use crate::sanitize::validate_args;

/// Build a manifest response from the allowlist.
///
/// Only allowlisted tools appear. A tool absent from `allow.toml` is never
/// advertised.
#[must_use]
pub fn build_manifest(node: &str, allowlist: &Allowlist) -> ManifestResponse {
    let tools = allowlist
        .tools
        .iter()
        .map(|e| ManifestEntry {
            name: e.name.clone(),
            description: e.description.clone(),
            permitted_flags: e.permitted_flags.clone(),
            permitted_args: e.permitted_args.clone(),
        })
        .collect();
    ManifestResponse::new(node, tools)
}

/// Process an invoke request.
///
/// Steps:
/// 1. Look up the tool in the allowlist; reject if absent.
/// 2. Validate all args against the permitted spec; reject if any fail.
/// 3. Delegate to the invoker.
pub fn handle_invoke(
    req: &InvokeRequest,
    allowlist: &Allowlist,
    invoker: &dyn Invoker,
) -> InvokeResponse {
    // Step 1: allowlist check.
    let entry = match allowlist.lookup(&req.tool) {
        Some(e) => e,
        None => {
            return InvokeResponse::error(
                &req.req_id,
                format!("tool '{}' is not in the allowlist", req.tool),
            );
        }
    };

    // Step 2: arg sanitization.
    if let Err(e) = validate_args(&req.args, &entry.permitted_flags, &entry.permitted_args) {
        return InvokeResponse::error(&req.req_id, format!("arg rejected: {e}"));
    }

    // Step 3: run.
    run_invoke(&req.req_id, &entry.path, &req.args, req.timeout_ms, invoker)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::allowlist::Allowlist;
    use crate::invoke::{DenyingInvoker, StubInvoker};
    use std::path::PathBuf;

    fn test_allowlist() -> Allowlist {
        use crate::allowlist::AllowEntry;
        Allowlist {
            tools: vec![AllowEntry {
                name: "echo-tool".to_owned(),
                path: PathBuf::from("/usr/bin/echo"),
                description: "test echo".to_owned(),
                permitted_flags: vec!["--format".to_owned()],
                permitted_args: vec!["hello".to_owned(), "world".to_owned()],
            }],
        }
    }

    #[test]
    fn manifest_contains_only_allowlisted_tools() {
        let al = test_allowlist();
        let manifest = build_manifest("laptop", &al);
        assert_eq!(manifest.tools.len(), 1);
        assert_eq!(manifest.tools[0].name, "echo-tool");
    }

    #[test]
    fn manifest_does_not_contain_unlisted_tools() {
        let al = test_allowlist();
        let manifest = build_manifest("laptop", &al);
        assert!(
            manifest.tools.iter().all(|t| t.name != "rm"),
            "rm must not appear"
        );
    }

    #[test]
    fn invoke_allowlisted_tool_runs() {
        let al = test_allowlist();
        let invoker = StubInvoker {
            stdout: b"hello\n".to_vec(),
            exit_code: 0,
            duration_ms: 2,
        };
        let req = InvokeRequest {
            req_id: "r1".to_owned(),
            node: "work".to_owned(),
            tool: "echo-tool".to_owned(),
            args: vec!["hello".to_owned()],
            timeout_ms: 5000,
        };
        let resp = handle_invoke(&req, &al, &invoker);
        assert!(resp.ok, "response must be ok");
        assert!(resp.exit_code.is_some());
        assert!(resp.duration_ms.is_some());
    }

    #[test]
    fn invoke_unlisted_tool_returns_error_no_spawn() {
        let al = test_allowlist();
        let invoker = DenyingInvoker::default();
        let req = InvokeRequest {
            req_id: "r2".to_owned(),
            node: "work".to_owned(),
            tool: "rm".to_owned(),
            args: vec![],
            timeout_ms: 5000,
        };
        let resp = handle_invoke(&req, &al, &invoker);
        assert!(!resp.ok, "must be rejected");
        assert!(resp.error.is_some());
        // DenyingInvoker.spawn_count must be 0 — we never reached the invoker.
        assert_eq!(
            invoker
                .spawn_count
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }

    #[test]
    fn invoke_bad_arg_returns_error_no_spawn() {
        let al = test_allowlist();
        let invoker = DenyingInvoker::default();
        let req = InvokeRequest {
            req_id: "r3".to_owned(),
            node: "work".to_owned(),
            tool: "echo-tool".to_owned(),
            args: vec!["hello; rm -rf /".to_owned()],
            timeout_ms: 5000,
        };
        let resp = handle_invoke(&req, &al, &invoker);
        assert!(!resp.ok, "must be rejected");
        assert_eq!(
            invoker
                .spawn_count
                .load(std::sync::atomic::Ordering::SeqCst),
            0
        );
    }
}
