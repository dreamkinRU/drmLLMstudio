use drm_obs::*;
use std::collections::HashMap;

fn rule(metric: &str, op: &str, threshold: f64) -> AlertRule {
    AlertRule {
        name: metric.to_string(),
        metric: metric.to_string(),
        op: op.to_string(),
        threshold,
        severity: Severity::Warn,
        enabled: true,
    }
}

#[test]
fn events_ring_buffer_retention_and_order() {
    let store = ObsStore::new(5, 3600);
    for i in 0..10 {
        store
            .emit("test", &format!("m{i}"), Level::Info, None, HashMap::new())
            .unwrap();
    }
    let events = store.events(100).unwrap();
    assert_eq!(events.len(), 5, "deque maxlen must cap events");
    assert_eq!(events[0].seq, 10, "newest first");
    assert_eq!(events[4].seq, 6);
    let snap = store.snapshot().unwrap();
    assert_eq!(snap.events_len, 5);
}

#[test]
fn secret_fields_are_redacted() {
    let store = ObsStore::default();
    let mut fields = HashMap::new();
    fields.insert("api_key".to_string(), "sk-live-123".into());
    fields.insert("Authorization".to_string(), "Bearer abc".into());
    fields.insert("note".to_string(), "token=abc123 tail".into());
    let ev = store.emit("t", "m", Level::Info, None, fields).unwrap();
    assert_eq!(ev.fields["api_key"], serde_json::json!("***"));
    assert_eq!(ev.fields["Authorization"], serde_json::json!("***"));
    assert_eq!(ev.fields["note"], serde_json::json!("token=*** tail"));
}

#[test]
fn correlation_id_validated() {
    let store = ObsStore::default();
    assert!(store
        .emit("t", "m", Level::Info, Some("bad id!"), HashMap::new())
        .is_err());
    let ev = store
        .emit("t", "m", Level::Info, Some("abc-123_X"), HashMap::new())
        .unwrap();
    assert_eq!(ev.correlation_id, "abc-123_X");
}

#[test]
fn alerts_fire_on_threshold_and_builtin_prefix() {
    let store = ObsStore::default();
    store.incr("vram.free", 100.0).unwrap();
    store.incr("router.quota.hard_stop:cloud", 1.0).unwrap();
    let rules = vec![
        rule("vram.free", "lt", 200.0),
        rule("vram.free", "ge", 200.0),
    ];
    let check = check_alerts(&store, &rules).unwrap();
    assert_eq!(check.active.len(), 2, "lt fires, ge fires; builtin fires");
    assert!(check
        .active
        .iter()
        .any(|a| a.builtin && a.name == "cloud-free-tier-exhausted"));
    assert!(check.active.iter().any(|a| !a.builtin && a.op == "lt"));
    // disabled rule not checked
    let mut disabled = rule("vram.free", "lt", 200.0);
    disabled.enabled = false;
    let check = check_alerts(&store, &[disabled]).unwrap();
    assert_eq!(check.checked, 0);
    assert_eq!(check.active.len(), 1, "only builtin");
}

#[test]
fn counters_capped_and_metric_validated() {
    let store = ObsStore::default();
    assert!(store.incr("", 1.0).is_err());
    for i in 0..MAX_COUNTERS {
        store.incr(&format!("m{i}"), 1.0).unwrap();
    }
    assert!(store.incr("one-too-many", 1.0).is_err());
}
