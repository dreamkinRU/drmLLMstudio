//! SEC-02 credential redaction guarantees.

use drm_router::credentials::{redact_text, Secret};
use drm_router::journal::scrub;

#[test]
fn secret_never_leaks_via_debug_display_or_redacted() {
    let secret = Secret::new("sk-live-abcdef987654");
    assert_eq!(format!("{secret}"), "[redacted]");
    assert_eq!(format!("{secret:?}"), "Secret([redacted])");
    assert_eq!(secret.redacted(), "[redacted]");
    assert_eq!(secret.expose(), "sk-live-abcdef987654");
    assert_ne!(format!("{secret}"), secret.expose());
}

#[test]
fn redact_text_scrubs_all_occurrences() {
    let text = "calling https://api.test with key sk-live-abcdef987654, again sk-live-abcdef987654";
    let scrubbed = redact_text(text, &["sk-live-abcdef987654"]);
    assert!(!scrubbed.contains("sk-live-abcdef987654"));
    assert_eq!(scrubbed.matches("[redacted]").count(), 2);
}

#[test]
fn redact_text_ignores_empty_secrets() {
    assert_eq!(redact_text("hello", &[""]), "hello");
}

#[test]
fn journal_scrub_removes_secrets_from_lines() {
    let line = "{\"error\":\"401 key=sk-live-abcdef987654 invalid\"}";
    let out = scrub(line, &["sk-live-abcdef987654"]);
    assert!(!out.contains("sk-live-abcdef987654"));
    assert!(out.contains("[redacted]"));
}
