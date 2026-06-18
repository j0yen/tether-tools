//! tether-tools — remote tool invocation over the fleet bus.
//!
//! Advertises an allowlisted subset of the laptop's tools over `wm.fleet.tools.*`
//! NATS subjects. The work node calls tools where they live; results travel back
//! over the bus. Deny-by-default: a tool absent from `allow.toml` is never
//! advertised and never executed.

pub mod allowlist;
pub mod invoke;
pub mod messages;
pub mod responder;
pub mod sanitize;

pub use allowlist::{AllowEntry, Allowlist};
pub use invoke::{InvokeError, InvokeResult, Invoker};
pub use messages::{InvokeRequest, InvokeResponse, ManifestEntry, ManifestResponse};
pub use sanitize::SanitizeError;
