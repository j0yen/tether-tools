//! AC8: cargo test green; no `unsafe`; no `sh -c` in source (grep-asserted);
//! `sigpipe::reset()` first in `main()`.

use std::path::Path;

fn src_files() -> Vec<std::path::PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs_files(&src, &mut files);
    files
}

fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn acceptance_ac8_no_sh_c_in_source() {
    let files = src_files();
    assert!(!files.is_empty(), "must find at least one .rs source file");
    for path in &files {
        let content = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
        // The grep assertion: "sh", "-c" must not appear together in any line.
        for (lineno, line) in content.lines().enumerate() {
            // Skip comment lines.
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !(line.contains("\"sh\"") && line.contains("\"-c\"")),
                "{}:{}: found 'sh -c' in source — no shell command construction allowed",
                path.display(),
                lineno + 1
            );
            // Also reject .arg("sh") .arg("-c") patterns.
            assert!(
                !line.contains(".arg(\"sh\")"),
                "{}:{}: found .arg(\"sh\") — no shell invocation allowed",
                path.display(),
                lineno + 1
            );
        }
    }
}

#[test]
fn acceptance_ac8_no_unsafe_keyword_in_source() {
    let files = src_files();
    for path in &files {
        let content = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("cannot read {path:?}: {e}"));
        for (lineno, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !line.contains("unsafe {") && !line.contains("unsafe fn"),
                "{}:{}: found unsafe block/fn — deny(unsafe_code) must hold",
                path.display(),
                lineno + 1
            );
        }
    }
}

#[test]
fn acceptance_ac8_sigpipe_reset_first_in_main() {
    let main_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    let content =
        std::fs::read_to_string(&main_path).expect("src/main.rs must exist");

    // Find the `fn main()` body and verify sigpipe::reset() appears before
    // any other statement.
    let mut in_main = false;
    let mut first_statement: Option<String> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "fn main() {" || trimmed.starts_with("fn main()") && trimmed.ends_with('{') {
            in_main = true;
            continue;
        }
        if in_main {
            // Skip empty lines and comments.
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            first_statement = Some(trimmed.to_owned());
            break;
        }
    }
    let first = first_statement.expect("fn main() must have a body");
    assert!(
        first.contains("sigpipe") && first.contains("reset"),
        "first statement in main() must be sigpipe::reset(); got: {first:?}"
    );
}
