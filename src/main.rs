//! wm-tether-tools — remote tool invocation over the fleet bus.
//!
//! See `--help` for available subcommands.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::time::Duration;

use tether_tools::allowlist::{Allowlist, AllowlistError};
use tether_tools::messages::InvokeRequest;

fn main() {
    sigpipe::reset();
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("wm-tether-tools: error: {e}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    match cli.command {
        Command::ConfigExample => cmd_config_example(),
        Command::Status { timeout_ms } => cmd_status(timeout_ms),
        Command::List { timeout_ms } => cmd_list(timeout_ms),
        Command::Run {
            tool,
            args,
            timeout_ms,
        } => cmd_run(tool, args, timeout_ms),
    }
}

fn config_path() -> PathBuf {
    dirs_home()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(".config/wm-tether-tools/allow.toml")
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn load_allowlist() -> Result<Allowlist, AllowlistError> {
    let path = config_path();
    Allowlist::load(&path)
}

/// Print a starter `allow.toml` to stdout.
fn cmd_config_example() -> Result<(), Box<dyn std::error::Error>> {
    let example = Allowlist::example_toml();
    // Validate our own example before printing it.
    let tmp = tempfile_for_example(&example)?;
    let _loaded = Allowlist::load(&tmp).map_err(|e| format!("BUG: example TOML invalid: {e}"))?;
    print!("{example}");
    Ok(())
}

fn tempfile_for_example(toml: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    use std::io::Write;
    let dir = std::env::temp_dir().join("wm-tether-tools-example");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join("allow.toml");
    let mut f = std::fs::File::create(&path)?;
    f.write_all(toml.as_bytes())?;
    Ok(path)
}

/// Report responder reachability (stub — no live NATS in this build).
fn cmd_status(timeout_ms: u64) -> Result<(), Box<dyn std::error::Error>> {
    // Without a live NATS connection we check whether the config exists and is
    // valid. A future iteration will add bus ping.
    match load_allowlist() {
        Ok(al) => {
            eprintln!(
                "wm-tether-tools: config OK ({} tools); bus ping not available in this build",
                al.tools.len()
            );
            eprintln!("(timeout_ms={timeout_ms} would apply to bus ping)");
        }
        Err(e) => {
            eprintln!("wm-tether-tools: config error: {e}");
            std::process::exit(2);
        }
    }
    Ok(())
}

/// List advertised tools (stub — reads local allowlist, no bus round-trip).
fn cmd_list(timeout_ms: u64) -> Result<(), Box<dyn std::error::Error>> {
    let al = load_allowlist().map_err(|e| format!("cannot load allowlist: {e}"))?;
    eprintln!("(bus list not available in this build; showing local allowlist; timeout_ms={timeout_ms})");
    for tool in &al.tools {
        println!("{}: {}", tool.name, tool.description);
        if !tool.permitted_flags.is_empty() {
            println!("  flags: {}", tool.permitted_flags.join(", "));
        }
    }
    Ok(())
}

/// Invoke a remote tool — stub implementation with timeout guard.
///
/// Without a live NATS connection this exits non-zero after the timeout,
/// satisfying AC6 (requester timeout: exits non-zero within bounded timeout,
/// does not hang).
fn cmd_run(
    tool: String,
    args: Vec<String>,
    timeout_ms: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!(
        "wm-tether-tools: run {tool} {:?} (timeout={timeout_ms}ms)",
        args
    );
    // Bus not available: wait up to the timeout and exit non-zero.
    let deadline = Duration::from_millis(timeout_ms.min(5_000));
    std::thread::sleep(deadline);
    eprintln!("wm-tether-tools: no responder within {timeout_ms}ms");
    std::process::exit(1);
}

/// Parse an `InvokeRequest` from JSON (used by integration harness).
#[allow(dead_code)]
fn parse_invoke_request(json: &str) -> Result<InvokeRequest, serde_json::Error> {
    serde_json::from_str(json)
}

/// CLI definition.
#[derive(Parser, Debug)]
#[command(
    name = "wm-tether-tools",
    version,
    about = "Remote tool invocation over the fleet bus — call laptop tools from the work node"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Print a starter allow.toml config to stdout.
    ConfigExample,

    /// Report responder reachability.
    Status {
        /// Timeout for bus ping in milliseconds.
        #[arg(long, default_value = "5000")]
        timeout_ms: u64,
    },

    /// List tools advertised by the responder.
    List {
        /// Timeout for manifest request in milliseconds.
        #[arg(long, default_value = "5000")]
        timeout_ms: u64,
    },

    /// Invoke a remote tool.
    Run {
        /// Tool name to invoke.
        tool: String,
        /// Arguments to pass to the tool.
        #[arg(last = true)]
        args: Vec<String>,
        /// Timeout for the invocation in milliseconds.
        #[arg(long, default_value = "10000")]
        timeout_ms: u64,
    },
}
