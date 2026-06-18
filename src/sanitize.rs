//! Argument sanitization for remote tool invocations.
//!
//! Validates that every argument in an `invoke` request:
//! - Does not contain shell metacharacters (`;`, `|`, `` ` ``, `$(`, `>`, `<`, `&`, `\n`, `\0`)
//! - Does not contain path-escape sequences (`../`, `..\\`)
//! - Matches one of the allowed flags (for `--`-prefixed args) or allowed positional patterns
//!
//! The subprocess is always launched via `Command` with an argv array; this
//! module is the pre-spawn gate.

use thiserror::Error;

/// Shell metacharacters that must not appear in any argument.
const SHELL_METACHARACTERS: &[&str] = &[
    ";", "|", "`", "$(", ">", "<", "&", "\n", "\0", "||", "&&", ">>",
];

/// Path-escape sequences that must not appear in any argument.
const PATH_ESCAPES: &[&str] = &["../", "..\\", "/..", "\\..", "~"];

/// Sanitization errors.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum SanitizeError {
    /// The argument contains a shell metacharacter.
    #[error("argument contains shell metacharacter {metachar:?}: {arg:?}")]
    ShellMetachar {
        /// The argument that triggered this error.
        arg: String,
        /// The specific metacharacter that was found.
        metachar: String,
    },

    /// The argument contains a path-escape sequence.
    #[error("argument contains path escape {escape:?}: {arg:?}")]
    PathEscape {
        /// The argument that triggered this error.
        arg: String,
        /// The specific escape sequence that was found.
        escape: String,
    },

    /// The flag is not in the permitted set.
    #[error("flag {flag:?} is not in the permitted set")]
    FlagNotPermitted {
        /// The flag that was rejected.
        flag: String,
    },

    /// A positional argument is not in the permitted set.
    #[error("positional arg {arg:?} is not in the permitted set")]
    PositionalNotPermitted {
        /// The positional argument that was rejected.
        arg: String,
    },
}

/// Validate a single argument against the allowlist entry's permitted spec.
///
/// `permitted_flags` — the list of allowed `--flag` prefixes.
/// `permitted_args`  — the list of allowed positional arg exact matches. If
///                     empty, no positional args are allowed at all.
///
/// # Errors
///
/// Returns [`SanitizeError`] if the argument fails any check.
pub fn validate_arg(
    arg: &str,
    permitted_flags: &[String],
    permitted_args: &[String],
) -> Result<(), SanitizeError> {
    // 1. Shell metacharacter check — applies to all args regardless of kind.
    for &meta in SHELL_METACHARACTERS {
        if arg.contains(meta) {
            return Err(SanitizeError::ShellMetachar {
                arg: arg.to_owned(),
                metachar: meta.to_owned(),
            });
        }
    }

    // 2. Path-escape check — applies to all args.
    for &escape in PATH_ESCAPES {
        if arg.contains(escape) {
            return Err(SanitizeError::PathEscape {
                arg: arg.to_owned(),
                escape: escape.to_owned(),
            });
        }
    }

    // 3. Flag vs. positional dispatch.
    if arg.starts_with('-') {
        // Flags must be in the permitted_flags list (prefix match on the
        // flag name, e.g. "--since" permits "--since=7d").
        let allowed = permitted_flags.iter().any(|pf| {
            // Exact match (e.g. "--json") or value-with-= (e.g. "--since=7d").
            arg == pf || arg.starts_with(&format!("{pf}="))
        });
        if !allowed {
            return Err(SanitizeError::FlagNotPermitted {
                flag: arg.to_owned(),
            });
        }
    } else {
        // Positional: must match an entry in permitted_args.
        if !permitted_args.iter().any(|pa| arg == pa) {
            return Err(SanitizeError::PositionalNotPermitted {
                arg: arg.to_owned(),
            });
        }
    }

    Ok(())
}

/// Validate all args for a tool invocation.
///
/// # Errors
///
/// Returns the first [`SanitizeError`] encountered.
pub fn validate_args(
    args: &[String],
    permitted_flags: &[String],
    permitted_args: &[String],
) -> Result<(), SanitizeError> {
    for arg in args {
        validate_arg(arg, permitted_flags, permitted_args)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags() -> Vec<String> {
        vec!["--since".to_owned(), "--limit".to_owned(), "--json".to_owned()]
    }

    fn posargs() -> Vec<String> {
        vec!["where".to_owned(), "list".to_owned()]
    }

    #[test]
    fn valid_flag_passes() {
        validate_arg("--since=7d", &flags(), &posargs()).expect("must pass");
    }

    #[test]
    fn valid_positional_passes() {
        validate_arg("where", &flags(), &posargs()).expect("must pass");
    }

    #[test]
    fn shell_semicolon_rejected() {
        let err = validate_arg("arg;rm", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::ShellMetachar { .. }), "{err}");
    }

    #[test]
    fn shell_pipe_rejected() {
        let err = validate_arg("arg|cat", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::ShellMetachar { .. }), "{err}");
    }

    #[test]
    fn shell_backtick_rejected() {
        let err = validate_arg("arg`id`", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::ShellMetachar { .. }), "{err}");
    }

    #[test]
    fn shell_dollar_paren_rejected() {
        let err = validate_arg("$(id)", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::ShellMetachar { .. }), "{err}");
    }

    #[test]
    fn shell_redirect_rejected() {
        let err = validate_arg(">file", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::ShellMetachar { .. }), "{err}");
    }

    #[test]
    fn path_escape_dotdot_rejected() {
        let err = validate_arg("../../etc/passwd", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::PathEscape { .. }), "{err}");
    }

    #[test]
    fn disallowed_flag_rejected() {
        let err = validate_arg("--rm-rf", &flags(), &posargs()).expect_err("must fail");
        assert!(matches!(err, SanitizeError::FlagNotPermitted { .. }), "{err}");
    }

    #[test]
    fn disallowed_positional_rejected() {
        let err = validate_arg("delete", &flags(), &posargs()).expect_err("must fail");
        assert!(
            matches!(err, SanitizeError::PositionalNotPermitted { .. }),
            "{err}"
        );
    }

    #[test]
    fn metachar_corpus_table_driven() {
        let metas = [";", "|", "`", "$(", ">", "<", "&", "\n", "\0"];
        for meta in metas {
            let arg = format!("arg{meta}inject");
            let err = validate_arg(&arg, &flags(), &posargs()).expect_err(meta);
            assert!(
                matches!(err, SanitizeError::ShellMetachar { .. } | SanitizeError::PathEscape { .. }),
                "expected shell/path error for {meta:?}, got: {err}"
            );
        }
    }

    #[test]
    fn empty_args_passes() {
        validate_args(&[], &flags(), &posargs()).expect("no args is fine");
    }
}
