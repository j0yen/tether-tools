//! Proptest invariants for tether-tools.
//!
//! Read-only: the edit-agent must not modify this file.

use proptest::prelude::*;
use tether_tools::sanitize::validate_arg;

proptest! {
    /// Any arg containing a semicolon must be rejected.
    #[test]
    fn prop_semicolon_always_rejected(prefix in "[a-zA-Z0-9]{0,10}", suffix in "[a-zA-Z0-9]{0,10}") {
        let arg = format!("{prefix};{suffix}");
        let result = validate_arg(&arg, &[], &[]);
        prop_assert!(result.is_err(), "semicolon in '{arg}' must be rejected");
    }

    /// Any arg containing a pipe must be rejected.
    #[test]
    fn prop_pipe_always_rejected(prefix in "[a-zA-Z0-9]{0,10}", suffix in "[a-zA-Z0-9]{0,10}") {
        let arg = format!("{prefix}|{suffix}");
        let result = validate_arg(&arg, &[], &[]);
        prop_assert!(result.is_err(), "pipe in '{arg}' must be rejected");
    }

    /// Any arg containing $( must be rejected.
    #[test]
    fn prop_dollar_paren_always_rejected(suffix in "[a-zA-Z0-9 ]{0,10}") {
        let arg = format!("$({suffix})");
        let result = validate_arg(&arg, &[], &[]);
        prop_assert!(result.is_err(), "$( in '{arg}' must be rejected");
    }

    /// An arg that is only alphanumeric is accepted as a positional if it's in the list.
    #[test]
    fn prop_clean_positional_accepted_if_listed(word in "[a-zA-Z]{1,20}") {
        let permitted = vec![word.clone()];
        let result = validate_arg(&word, &[], &permitted);
        prop_assert!(result.is_ok(), "clean positional '{word}' in permitted list must be accepted");
    }

    /// A known flag is accepted when in permitted_flags.
    #[test]
    fn prop_known_flag_accepted(name in "[a-zA-Z]{1,15}") {
        let flag = format!("--{name}");
        let permitted = vec![flag.clone()];
        let result = validate_arg(&flag, &permitted, &[]);
        prop_assert!(result.is_ok(), "permitted flag '{flag}' must be accepted");
    }
}
