//! Credential handling with mandatory redaction (SEC-02).
//!
//! Secrets are never printed: `Debug` and `Display` render a fixed mask, the
//! inner value is reachable only through the explicit [`Secret::expose`].
//! `redact_text` scrubs secret material out of arbitrary log/journal text.

use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Explicit, auditable access to the raw secret for the actual provider call.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Redacted form for logs/journals. Never contains secret material.
    pub fn redacted(&self) -> &'static str {
        "[redacted]"
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([redacted])")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.redacted())
    }
}

/// Replace every occurrence of each secret in `text` with `[redacted]`.
/// Used before any line reaches the routing journal or a log.
pub fn redact_text(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_owned();
    for secret in secrets {
        if !secret.is_empty() {
            out = out.replace(secret, "[redacted]");
        }
    }
    out
}
