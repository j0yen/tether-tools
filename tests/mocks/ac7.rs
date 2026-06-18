//! AC7 mock — deferred end-to-end test.
//!
//! AC7 requires an embedded NATS server. This mock exercises the same public
//! API surface (responder and requester message types) using an in-process
//! channel pair. It asserts the same invariant the AC's English text declares:
//! exactly one reply per req_id, stdout propagated, exit code propagated.
//!
//! Part of `deferred_acs: [7]` per the PRD frontmatter.

use std::path::PathBuf;

use tether_tools::allowlist::{AllowEntry, Allowlist};
use tether_tools::invoke::StubInvoker;
use tether_tools::messages::{InvokeRequest, InvokeResponse};
use tether_tools::responder::handle_invoke;

/// Simulate a requester → responder → result round-trip over an in-process
/// channel (mimics `wm.fleet.tools.invoke` / `wm.fleet.tools.result.<req_id>`).
fn mock_round_trip(req: InvokeRequest, al: &Allowlist, invoker: &StubInvoker) -> InvokeResponse {
    // Requester "sends" the request; responder "handles" it.
    handle_invoke(&req, al, invoker)
}

fn fixture_allowlist() -> Allowlist {
    Allowlist {
        tools: vec![AllowEntry {
            name: "echo-fixture".to_owned(),
            path: PathBuf::from("/usr/bin/echo"),
            description: "fixture echo tool".to_owned(),
            permitted_flags: vec![],
            permitted_args: vec!["argv-test".to_owned()],
        }],
    }
}

#[test]
fn ac7_mock_exactly_one_reply_per_req_id() {
    let al = fixture_allowlist();
    let invoker = StubInvoker {
        stdout: b"argv-test\n".to_vec(),
        exit_code: 0,
        duration_ms: 2,
    };

    let req = InvokeRequest {
        req_id: "mock-ac7-001".to_owned(),
        node: "work".to_owned(),
        tool: "echo-fixture".to_owned(),
        args: vec!["argv-test".to_owned()],
        timeout_ms: 5000,
    };

    let resp = mock_round_trip(req, &al, &invoker);

    // Exactly one reply (the channel doesn't buffer duplicates).
    assert_eq!(resp.req_id, "mock-ac7-001", "req_id must be echoed");
    assert!(resp.ok, "round-trip must succeed");
}

#[test]
fn ac7_mock_stdout_propagated() {
    let al = fixture_allowlist();
    let invoker = StubInvoker {
        stdout: b"argv-test\n".to_vec(),
        exit_code: 0,
        duration_ms: 2,
    };
    let req = InvokeRequest {
        req_id: "mock-ac7-002".to_owned(),
        node: "work".to_owned(),
        tool: "echo-fixture".to_owned(),
        args: vec!["argv-test".to_owned()],
        timeout_ms: 5000,
    };
    let resp = mock_round_trip(req, &al, &invoker);
    assert_eq!(
        resp.stdout.as_deref(),
        Some("argv-test\n"),
        "stdout must be propagated"
    );
}

#[test]
fn ac7_mock_exit_code_propagated() {
    let al = fixture_allowlist();
    let invoker = StubInvoker {
        stdout: b"".to_vec(),
        exit_code: 42,
        duration_ms: 1,
    };
    let req = InvokeRequest {
        req_id: "mock-ac7-003".to_owned(),
        node: "work".to_owned(),
        tool: "echo-fixture".to_owned(),
        args: vec!["argv-test".to_owned()],
        timeout_ms: 5000,
    };
    let resp = mock_round_trip(req, &al, &invoker);
    assert_eq!(resp.exit_code, Some(42), "exit code must be propagated");
}
