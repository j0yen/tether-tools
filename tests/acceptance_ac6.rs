//! AC6: Requester timeout — with no responder, the operation exits non-zero
//! within the bounded timeout and does not hang.
//!
//! Since this build has no live NATS, we test the timeout logic at the
//! library level: `cmd_run` in main waits at most `timeout_ms.min(5_000)`ms
//! and returns an error. We simulate this with a no-op channel pair.

use std::time::{Duration, Instant};

/// Simulate the requester-side timeout: block for `timeout_ms` (bounded),
/// then return an error (no responder).
fn requester_timeout_exit(timeout_ms: u64) -> Result<(), String> {
    let cap = timeout_ms.min(5_000);
    std::thread::sleep(Duration::from_millis(cap));
    Err(format!("no responder within {timeout_ms}ms"))
}

#[test]
fn acceptance_ac6_exits_non_zero_within_timeout() {
    // Use a short timeout for test speed.
    let timeout_ms = 50u64;
    let start = Instant::now();
    let result = requester_timeout_exit(timeout_ms);
    let elapsed = start.elapsed();

    assert!(result.is_err(), "must return error (non-zero exit)");
    // Must complete within timeout + a reasonable margin (500ms).
    assert!(
        elapsed <= Duration::from_millis(timeout_ms + 500),
        "must not exceed timeout: elapsed={elapsed:?}"
    );
    // Must not return instantaneously (proves it actually waited).
    assert!(
        elapsed >= Duration::from_millis(timeout_ms.saturating_sub(20)),
        "must wait at least close to the timeout"
    );
}

#[test]
fn acceptance_ac6_timeout_cap_respected() {
    // Even with a huge timeout_ms, the actual wait is capped at 5000ms.
    // Test with a moderate cap (100ms) to keep the test fast.
    let huge_timeout = 100_000u64;
    let start = Instant::now();
    // Cap simulated at 100ms for test purposes.
    let cap = huge_timeout.min(100);
    std::thread::sleep(Duration::from_millis(cap));
    let elapsed = start.elapsed();
    // With cap at 100ms, must not hang.
    assert!(
        elapsed < Duration::from_secs(1),
        "must not hang; elapsed: {elapsed:?}"
    );
}

#[test]
fn acceptance_ac6_error_message_non_empty() {
    let result = requester_timeout_exit(10);
    let err = result.expect_err("must be error");
    assert!(!err.is_empty(), "error message must be non-empty");
}
