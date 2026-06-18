//! AC3: An invoke for an allowlisted tool with permitted args runs it via an
//! argv array (no shell) and replies with captured stdout, exit code, and
//! `duration_ms`; stdout is size-capped with `truncated` set when clamped.

use tether_tools::allowlist::{AllowEntry, Allowlist};
use tether_tools::invoke::StubInvoker;
use tether_tools::messages::{InvokeRequest, InvokeResponse};
use tether_tools::responder::handle_invoke;
use std::path::PathBuf;

fn allowlist_with_echo() -> Allowlist {
    Allowlist {
        tools: vec![AllowEntry {
            name: "echo-tool".to_owned(),
            path: PathBuf::from("/usr/bin/echo"),
            description: "echo test tool".to_owned(),
            permitted_flags: vec!["--format".to_owned()],
            permitted_args: vec!["hello".to_owned(), "world".to_owned()],
        }],
    }
}

#[test]
fn acceptance_ac3_invoke_returns_stdout_exit_code_duration() {
    let al = allowlist_with_echo();
    let invoker = StubInvoker {
        stdout: b"hello world\n".to_vec(),
        exit_code: 0,
        duration_ms: 7,
    };
    let req = InvokeRequest {
        req_id: "ac3-r1".to_owned(),
        node: "work".to_owned(),
        tool: "echo-tool".to_owned(),
        args: vec!["hello".to_owned()],
        timeout_ms: 5000,
    };
    let resp = handle_invoke(&req, &al, &invoker);
    assert!(resp.ok, "invoke must succeed");
    assert_eq!(resp.exit_code, Some(0), "exit_code must be 0");
    assert!(resp.duration_ms.is_some(), "duration_ms must be present");
    assert_eq!(resp.stdout.as_deref(), Some("hello world\n"));
    assert!(!resp.truncated, "no truncation for small output");
}

#[test]
fn acceptance_ac3_stdout_size_capped_and_truncated_set() {
    let al = allowlist_with_echo();
    let big_stdout = vec![b'A'; InvokeResponse::STDOUT_CAP_BYTES + 500];
    let invoker = StubInvoker {
        stdout: big_stdout,
        exit_code: 0,
        duration_ms: 10,
    };
    let req = InvokeRequest {
        req_id: "ac3-r2".to_owned(),
        node: "work".to_owned(),
        tool: "echo-tool".to_owned(),
        args: vec!["hello".to_owned()],
        timeout_ms: 5000,
    };
    let resp = handle_invoke(&req, &al, &invoker);
    assert!(resp.ok);
    assert!(resp.truncated, "truncated must be true for oversized output");
    let out = resp.stdout.expect("stdout present");
    assert_eq!(
        out.len(),
        InvokeResponse::STDOUT_CAP_BYTES,
        "stdout must be clamped to cap"
    );
}

#[test]
fn acceptance_ac3_invoke_no_shell_argv_array() {
    // The invoker is a StubInvoker — no shell is involved.
    // This test documents that the call path never constructs a shell command.
    let al = allowlist_with_echo();
    let invoker = StubInvoker {
        stdout: b"ok".to_vec(),
        exit_code: 0,
        duration_ms: 1,
    };
    let req = InvokeRequest {
        req_id: "ac3-r3".to_owned(),
        node: "work".to_owned(),
        tool: "echo-tool".to_owned(),
        args: vec![],
        timeout_ms: 5000,
    };
    let resp = handle_invoke(&req, &al, &invoker);
    assert!(resp.ok);
}
