//! Tool invocation logic — runs a binary via `Command` (argv array, no shell).
//!
//! The `Invoker` trait lets tests inject a fake runner to assert no spawn
//! happens for blocked requests without needing a real binary.

use std::path::Path;
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::messages::InvokeResponse;

/// Errors that can arise during invocation.
#[derive(Debug, Error)]
pub enum InvokeError {
    /// The tool binary could not be started.
    #[error("failed to spawn {path:?}: {source}")]
    Spawn {
        /// Path to the binary that failed to spawn.
        path: std::path::PathBuf,
        /// Underlying I/O error from the OS.
        #[source]
        source: std::io::Error,
    },

    /// The tool process timed out.
    #[error("tool timed out after {timeout_ms}ms")]
    Timeout {
        /// The configured timeout that was exceeded, in milliseconds.
        timeout_ms: u64,
    },

    /// The tool was killed by a signal (Unix).
    #[error("tool killed by signal")]
    Signal,
}

/// Result of a tool invocation (before wrapping into a wire message).
#[derive(Debug)]
pub struct InvokeResult {
    /// Captured stdout bytes (before size-cap).
    pub stdout: Vec<u8>,
    /// Exit code.
    pub exit_code: i32,
    /// Wall-clock duration in milliseconds.
    pub duration_ms: u64,
}

/// Trait for running a tool binary.
///
/// The production impl shells out via `std::process::Command`. Tests inject
/// a `FakeInvoker` to assert no process is spawned for denied requests.
pub trait Invoker {
    /// Run the binary at `path` with `args` and a `timeout_ms` deadline.
    ///
    /// # Errors
    ///
    /// Returns [`InvokeError`] if the process cannot be started, times out,
    /// or is killed by a signal.
    fn run(
        &self,
        path: &Path,
        args: &[String],
        timeout_ms: u64,
    ) -> Result<InvokeResult, InvokeError>;
}

/// Production invoker — spawns the binary via argv array (no shell).
#[derive(Debug, Default, Clone)]
pub struct ProcessInvoker;

impl Invoker for ProcessInvoker {
    fn run(
        &self,
        path: &Path,
        args: &[String],
        timeout_ms: u64,
    ) -> Result<InvokeResult, InvokeError> {
        let start = Instant::now();
        let timeout = Duration::from_millis(timeout_ms);

        let mut child = std::process::Command::new(path)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|source| InvokeError::Spawn {
                path: path.to_owned(),
                source,
            })?;

        // Poll for completion up to the timeout.
        loop {
            match child
                .try_wait()
                .map_err(|source| InvokeError::Spawn {
                    path: path.to_owned(),
                    source,
                })? {
                Some(status) => {
                    let duration_ms = start.elapsed().as_millis() as u64;
                    let exit_code = get_exit_code(status)?;
                    // Read stdout from the child.
                    let stdout = if let Some(mut out) = child.stdout.take() {
                        let mut buf = Vec::new();
                        use std::io::Read;
                        out.read_to_end(&mut buf).unwrap_or(0);
                        buf
                    } else {
                        Vec::new()
                    };
                    return Ok(InvokeResult {
                        stdout,
                        exit_code,
                        duration_ms,
                    });
                }
                None => {
                    if start.elapsed() >= timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(InvokeError::Timeout { timeout_ms });
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }
}

fn get_exit_code(status: std::process::ExitStatus) -> Result<i32, InvokeError> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            if sig != 0 {
                return Err(InvokeError::Signal);
            }
        }
    }
    Ok(status.code().unwrap_or(-1))
}

/// A counting fake invoker for tests. Panics if `run` is called — used to
/// assert that denied requests never spawn a process.
#[derive(Debug, Default)]
pub struct DenyingInvoker {
    /// Number of times `run` was called. Should remain 0 for denied requests.
    pub spawn_count: std::sync::atomic::AtomicUsize,
}

impl Invoker for DenyingInvoker {
    fn run(
        &self,
        _path: &Path,
        _args: &[String],
        _timeout_ms: u64,
    ) -> Result<InvokeResult, InvokeError> {
        self.spawn_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        // Simulate a spawn that records the attempt but doesn't actually run.
        Err(InvokeError::Spawn {
            path: _path.to_owned(),
            source: std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "DenyingInvoker: spawn blocked",
            ),
        })
    }
}

/// A fake invoker that returns a fixed stdout payload.
#[derive(Debug)]
pub struct StubInvoker {
    /// Stdout to return.
    pub stdout: Vec<u8>,
    /// Exit code to return.
    pub exit_code: i32,
    /// Duration to report.
    pub duration_ms: u64,
}

impl Invoker for StubInvoker {
    fn run(
        &self,
        _path: &Path,
        _args: &[String],
        _timeout_ms: u64,
    ) -> Result<InvokeResult, InvokeError> {
        Ok(InvokeResult {
            stdout: self.stdout.clone(),
            exit_code: self.exit_code,
            duration_ms: self.duration_ms,
        })
    }
}

/// Process an invoke request with sanitization already done, using the given invoker.
///
/// # Errors
///
/// Returns [`InvokeError`] if the invoker fails.
pub fn run_invoke(
    req_id: &str,
    path: &Path,
    args: &[String],
    timeout_ms: u64,
    invoker: &dyn Invoker,
) -> InvokeResponse {
    match invoker.run(path, args, timeout_ms) {
        Ok(result) => {
            InvokeResponse::success(req_id, result.stdout, result.exit_code, result.duration_ms)
        }
        Err(e) => InvokeResponse::error(req_id, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn stub_invoker_returns_fixed_output() {
        let invoker = StubInvoker {
            stdout: b"hello world\n".to_vec(),
            exit_code: 0,
            duration_ms: 5,
        };
        let result = invoker
            .run(&PathBuf::from("/fake/tool"), &[], 1000)
            .expect("stub must succeed");
        assert_eq!(result.exit_code, 0);
        assert_eq!(result.stdout, b"hello world\n");
        assert_eq!(result.duration_ms, 5);
    }

    #[test]
    fn run_invoke_success() {
        let invoker = StubInvoker {
            stdout: b"output".to_vec(),
            exit_code: 0,
            duration_ms: 3,
        };
        let resp = run_invoke("r1", &PathBuf::from("/fake"), &[], 1000, &invoker);
        assert!(resp.ok);
        assert_eq!(resp.exit_code, Some(0));
        assert_eq!(resp.stdout.as_deref(), Some("output"));
        assert!(resp.duration_ms.is_some());
    }

    #[test]
    fn run_invoke_error_returns_ok_false() {
        let invoker = DenyingInvoker::default();
        let resp = run_invoke("r2", &PathBuf::from("/fake"), &[], 1000, &invoker);
        assert!(!resp.ok);
        assert!(resp.error.is_some());
    }
}
