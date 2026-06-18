//! AC4: An invoke for a tool NOT in the allowlist is rejected with an error
//! reply and no process is spawned (asserted via `DenyingInvoker`).

use tether_tools::allowlist::{AllowEntry, Allowlist};
use tether_tools::invoke::DenyingInvoker;
use tether_tools::messages::InvokeRequest;
use tether_tools::responder::handle_invoke;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

fn allowlist_with_recall() -> Allowlist {
    Allowlist {
        tools: vec![AllowEntry {
            name: "recall".to_owned(),
            path: PathBuf::from("/home/jsy/.local/bin/recall"),
            description: "memory query".to_owned(),
            permitted_flags: vec!["--json".to_owned()],
            permitted_args: vec!["where".to_owned()],
        }],
    }
}

fn make_req(tool: &str) -> InvokeRequest {
    InvokeRequest {
        req_id: format!("ac4-{tool}"),
        node: "work".to_owned(),
        tool: tool.to_owned(),
        args: vec![],
        timeout_ms: 5000,
    }
}

#[test]
fn acceptance_ac4_unlisted_tool_rejected_no_spawn() {
    let al = allowlist_with_recall();
    let invoker = DenyingInvoker::default();

    let resp = handle_invoke(&make_req("rm"), &al, &invoker);

    assert!(!resp.ok, "must be rejected");
    assert!(resp.error.is_some(), "error field must be populated");
    assert_eq!(
        invoker.spawn_count.load(Ordering::SeqCst),
        0,
        "no process must have been spawned"
    );
}

#[test]
fn acceptance_ac4_several_dangerous_tools_all_rejected() {
    let al = allowlist_with_recall();
    for tool in ["rm", "bash", "sh", "curl", "wget", "python3", "nc"] {
        let invoker = DenyingInvoker::default();
        let resp = handle_invoke(&make_req(tool), &al, &invoker);
        assert!(!resp.ok, "'{tool}' must be rejected");
        assert_eq!(
            invoker.spawn_count.load(Ordering::SeqCst),
            0,
            "'{tool}': no spawn must have occurred"
        );
    }
}

#[test]
fn acceptance_ac4_listed_tool_is_not_rejected() {
    use tether_tools::invoke::StubInvoker;
    let al = allowlist_with_recall();
    let invoker = StubInvoker {
        stdout: b"result\n".to_vec(),
        exit_code: 0,
        duration_ms: 1,
    };
    let req = InvokeRequest {
        req_id: "ac4-recall".to_owned(),
        node: "work".to_owned(),
        tool: "recall".to_owned(),
        args: vec!["where".to_owned()],
        timeout_ms: 5000,
    };
    let resp = handle_invoke(&req, &al, &invoker);
    assert!(resp.ok, "recall is allowlisted and must succeed");
}
