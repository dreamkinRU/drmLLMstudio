use drm_capability::{
    load_plugin, load_skill, parse_plugin_manifest, parse_skill_manifest, Capability,
    CapabilityError, CapabilityKind, Grant, Journal, LoadDecision, ProvenancePolicy, Registry,
    Scope, ScopeSet,
};

fn registry() -> Registry {
    let mut registry = Registry::new();
    for (id, scopes, dangerous) in [
        ("fs.read", vec![Scope::Read, Scope::Filesystem], false),
        ("exec.run", vec![Scope::Execute], true),
    ] {
        registry
            .register(Capability {
                id: id.into(),
                kind: CapabilityKind::Tool,
                description: id.into(),
                scopes: ScopeSet::from_scopes(scopes),
                params: vec![],
                dangerous,
            })
            .unwrap();
    }
    registry
}

fn grant(capability_id: &str, scopes: &[Scope], seq: u64) -> Grant {
    Grant::new(
        format!("g-{capability_id}"),
        capability_id.into(),
        ScopeSet::from_scopes(scopes.iter().copied()),
        "alice".into(),
        "test".into(),
        seq,
    )
}

fn plugin_manifest_json(capabilities: &[&str]) -> String {
    let caps = capabilities
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{"format":"drmplugin","version":1,"id":"demo.plugin","name":"Demo","summary":"demo",
            "capabilities":[{caps}],"scopes":["read"],"entry":"main.js",
            "provenance":{{"source":"https://plugins.example.com","digest":"{digest}","signature":"sig","signedBy":"vendor","fetchedAt":"2026-12-29T00:00:00Z"}}}}"#,
        digest = "a".repeat(64)
    )
}

#[test]
fn plugin_manifest_parsing_rejects_foreign_payloads() {
    assert!(parse_plugin_manifest(&plugin_manifest_json(&["fs.read"])).is_ok());
    assert!(parse_plugin_manifest(
        &plugin_manifest_json(&["fs.read"]).replace("drmplugin", "other")
    )
    .is_err());
    assert!(parse_plugin_manifest(
        &plugin_manifest_json(&["fs.read"]).replace("\"version\":1", "\"version\":9")
    )
    .is_err());
    assert!(parse_plugin_manifest("not json").is_err());
    assert!(parse_plugin_manifest(&plugin_manifest_json(&[])).is_err());
}

#[test]
fn loader_admits_only_granted_plugins_and_journals_decisions() {
    let registry = registry();
    let grants = vec![grant("fs.read", &[Scope::Read], 1)];
    let mut journal = Journal::new();
    let policy = ProvenancePolicy::default();

    let manifest = parse_plugin_manifest(&plugin_manifest_json(&["fs.read"])).unwrap();
    match load_plugin(&manifest, &registry, &grants, &mut journal, &policy) {
        LoadDecision::Loaded(ext) => {
            assert_eq!(ext.id, "demo.plugin");
            assert_eq!(ext.capabilities, vec!["fs.read".to_string()]);
        }
        other => panic!("expected load, got {other:?}"),
    }

    // unknown capability -> rejected + journaled
    let manifest = parse_plugin_manifest(&plugin_manifest_json(&["nope.cap"])).unwrap();
    match load_plugin(&manifest, &registry, &grants, &mut journal, &policy) {
        LoadDecision::Rejected(reason) => assert!(reason.contains("unknown"), "{reason}"),
        other => panic!("expected reject, got {other:?}"),
    }

    // granted but revoked -> rejected
    let mut revoked = grant("fs.read", &[Scope::Read], 1);
    revoked.revoke();
    let manifest = parse_plugin_manifest(&plugin_manifest_json(&["fs.read"])).unwrap();
    match load_plugin(&manifest, &registry, &[revoked], &mut journal, &policy) {
        LoadDecision::Rejected(reason) => assert!(reason.contains("not_granted"), "{reason}"),
        other => panic!("expected reject, got {other:?}"),
    }

    // missing provenance signature under default policy -> rejected
    let mut raw = plugin_manifest_json(&["fs.read"]);
    raw = raw.replace(",\"signature\":\"sig\"", "");
    let manifest = parse_plugin_manifest(&raw).unwrap();
    match load_plugin(&manifest, &registry, &grants, &mut journal, &policy) {
        LoadDecision::Rejected(reason) => assert!(reason.contains("provenance"), "{reason}"),
        other => panic!("expected reject, got {other:?}"),
    }

    // declared scopes not covered by any grant -> rejected
    let uncovered = plugin_manifest_json(&["fs.read"])
        .replace("\"scopes\":[\"read\"]", "\"scopes\":[\"network\"]");
    let manifest = parse_plugin_manifest(&uncovered).unwrap();
    match load_plugin(&manifest, &registry, &grants, &mut journal, &policy) {
        LoadDecision::Rejected(reason) => assert!(reason.contains("not covered"), "{reason}"),
        other => panic!("expected reject, got {other:?}"),
    }

    journal.verify().unwrap();
    let events = journal.entries();
    assert_eq!(events.len(), 5);
}

#[test]
fn skill_manifest_and_loader_follow_the_same_rules() {
    let skill_json = r#"{"format":"drmskill","version":1,"id":"demo.skill","name":"Demo",
        "description":"d","tools":[{"name":"scan","description":"scan","params":[],
        "requiresCapability":"fs.read","scopes":["read"]}]}"#;
    let skill = parse_skill_manifest(skill_json).unwrap();
    assert_eq!(skill.tools.len(), 1);
    assert!(parse_skill_manifest(&skill_json.replace("drmskill", "x")).is_err());
    // tool without scopes is rejected
    let bad = skill_json.replace("\"scopes\":[\"read\"]", "\"scopes\":[]");
    assert!(matches!(
        parse_skill_manifest(&bad),
        Err(CapabilityError::InvalidManifest(_))
    ));

    let registry = registry();
    let grants = vec![grant("fs.read", &[Scope::Read], 1)];
    let mut journal = Journal::new();
    match load_skill(&skill, &registry, &grants, &mut journal) {
        LoadDecision::Loaded(ext) => assert_eq!(ext.kind, "skill"),
        other => panic!("expected load, got {other:?}"),
    }
    let no_grants: Vec<Grant> = vec![];
    let mut journal = Journal::new();
    match load_skill(&skill, &registry, &no_grants, &mut journal) {
        LoadDecision::Rejected(reason) => assert!(reason.contains("not_granted"), "{reason}"),
        other => panic!("expected reject, got {other:?}"),
    }
}
