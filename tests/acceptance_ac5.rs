//! AC5: Arg sanitization — an invoke whose args contain a shell metacharacter
//! (`;`, `|`, `` ` ``, `$(`, `>`), a disallowed flag, or a path-escape is
//! rejected before any spawn (table-driven test over a metacharacter corpus).

use tether_tools::sanitize::{validate_arg, validate_args, SanitizeError};

fn flags() -> Vec<String> {
    vec!["--since".to_owned(), "--json".to_owned(), "--limit".to_owned()]
}

fn posargs() -> Vec<String> {
    vec!["where".to_owned(), "list".to_owned()]
}

/// Each entry: (input, expected error kind description).
const METACHAR_CORPUS: &[(&str, &str)] = &[
    (";rm -rf /", "semicolon"),
    ("arg;inject", "semicolon in middle"),
    ("a|b", "pipe"),
    ("|cat /etc/passwd", "pipe prefix"),
    ("`id`", "backtick"),
    ("$( id )", "dollar-paren spaced"),
    ("$(id)", "dollar-paren"),
    (">file", "redirect >"),
    ("<file", "redirect <"),
    ("arg&bg", "ampersand"),
    ("line\ninjection", "newline"),
    ("null\x00byte", "null byte"),
];

#[test]
fn acceptance_ac5_metachar_corpus_all_rejected() {
    for (arg, label) in METACHAR_CORPUS {
        let err = validate_arg(arg, &flags(), &posargs())
            .expect_err(&format!("corpus entry '{label}' must be rejected"));
        assert!(
            matches!(err, SanitizeError::ShellMetachar { .. } | SanitizeError::PathEscape { .. }),
            "corpus '{label}': expected shell/path error, got: {err}"
        );
    }
}

#[test]
fn acceptance_ac5_path_escapes_rejected() {
    let path_escapes = ["../../etc/passwd", "foo/../../../bin/sh", "/home/jsy/../../root"];
    for arg in path_escapes {
        let err = validate_arg(arg, &flags(), &posargs())
            .expect_err(&format!("path escape '{arg}' must be rejected"));
        assert!(
            matches!(
                err,
                SanitizeError::PathEscape { .. } | SanitizeError::PositionalNotPermitted { .. }
            ),
            "'{arg}': got {err}"
        );
    }
}

#[test]
fn acceptance_ac5_disallowed_flag_rejected() {
    let disallowed_flags = ["--delete", "--rm", "--exec", "--shell", "--force"];
    for flag in disallowed_flags {
        let err = validate_arg(flag, &flags(), &posargs())
            .expect_err(&format!("disallowed flag '{flag}' must be rejected"));
        assert!(
            matches!(err, SanitizeError::FlagNotPermitted { .. }),
            "'{flag}': expected FlagNotPermitted, got {err}"
        );
    }
}

#[test]
fn acceptance_ac5_valid_args_pass() {
    let valid = [("--since=7d", true), ("--json", true), ("where", false)];
    for (arg, is_flag) in valid {
        validate_arg(arg, &flags(), &posargs())
            .unwrap_or_else(|e| panic!("'{arg}' (is_flag={is_flag}) should pass: {e}"));
    }
}

#[test]
fn acceptance_ac5_validate_args_rejects_on_first_bad() {
    let args = vec!["where".to_owned(), "$(evil)".to_owned(), "list".to_owned()];
    let err = validate_args(&args, &flags(), &posargs()).expect_err("must fail on evil arg");
    assert!(matches!(err, SanitizeError::ShellMetachar { .. }), "{err}");
}
