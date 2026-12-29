use drm_capability::{
    effective_grant, parse_snapshot, serialize_snapshot, validate_snapshot_against_registry,
    Capability, CapabilityError, CapabilityKind, FullAccessToggle, Grant, GrantStatus, Registry,
    Scope, ScopeSet, STORE_FORMAT,
};

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry
        .register(Capability {
            id: "fs.read".into(),
            kind: CapabilityKind::Tool,
            description: "read files".into(),
            scopes: ScopeSet::from_scopes([Scope::Read, Scope::Filesystem]),
            params: vec![],
            dangerous: false,
        })
        .unwrap();
    registry
}

#[test]
fn full_access_toggle_requires_explicit_reasoned_transitions() {
    let mut toggle = FullAccessToggle::new();
    assert!(!toggle.is_granted());
    assert!(matches!(
        toggle.grant(1),
        Err(CapabilityError::InvalidTransitionState)
    ));
    assert!(matches!(
        toggle.revoke(),
        Err(CapabilityError::InvalidTransitionState)
    ));
    assert!(toggle.request("alice", "").is_err());
    toggle.request("alice", "debug incident").unwrap();
    assert!(toggle.request("bob", "again").is_err());
    toggle.grant(7).unwrap();
    assert!(toggle.is_granted());
    toggle.revoke().unwrap();
    assert!(!toggle.is_granted());
    toggle.request("alice", "second").unwrap();
    toggle.deny().unwrap();
    assert_eq!(toggle.state, drm_capability::FullAccessState::Denied);
}

#[test]
fn grant_lifecycle_effective_revoked_and_expired() {
    let mut grant = Grant::new(
        "g1".into(),
        "fs.read".into(),
        ScopeSet::single(Scope::Read),
        "alice".into(),
        "test".into(),
        1,
    );
    assert!(effective_grant(&grant, 5).is_ok());
    let expiring = Grant::new(
        "g2".into(),
        "fs.read".into(),
        ScopeSet::single(Scope::Read),
        "alice".into(),
        "test".into(),
        1,
    )
    .with_expiry(10);
    assert!(effective_grant(&expiring, 9).is_ok());
    assert!(matches!(
        effective_grant(&expiring, 10),
        Err(CapabilityError::GrantExpired(_))
    ));
    grant.revoke();
    assert_eq!(grant.status, GrantStatus::Revoked);
    assert!(matches!(
        effective_grant(&grant, 5),
        Err(CapabilityError::GrantRevoked(_))
    ));
}

#[test]
fn snapshot_roundtrip_and_tamper_rejection() {
    let grants = vec![Grant::new(
        "g1".into(),
        "fs.read".into(),
        ScopeSet::single(Scope::Read),
        "alice".into(),
        "test".into(),
        1,
    )];
    let toggle = FullAccessToggle::new();
    let raw = serialize_snapshot(&grants, &toggle, 3);
    let parsed = parse_snapshot(&raw).unwrap();
    assert_eq!(parsed.format, STORE_FORMAT);
    assert_eq!(parsed.grants.len(), 1);
    assert_eq!(parsed.journal_head, 3);
    validate_snapshot_against_registry(&parsed, &registry()).unwrap();

    assert!(parse_snapshot("").is_err());
    assert!(parse_snapshot("not json").is_err());
    assert!(parse_snapshot(&raw.replace(STORE_FORMAT, "other")).is_err());
    assert!(parse_snapshot(&raw.replace("\"version\":1", "\"version\":2")).is_err());
    assert!(
        parse_snapshot(&raw.replace("\"journalHead\":3", "\"journalHead\":3,\"extra\":1")).is_err()
    );
    assert!(parse_snapshot(&"x".repeat(300 * 1024)).is_err());

    // grant referencing an unknown capability is rejected against registry
    let bad = vec![Grant::new(
        "g9".into(),
        "unknown.cap".into(),
        ScopeSet::single(Scope::Read),
        "alice".into(),
        "test".into(),
        1,
    )];
    let bad_snapshot = parse_snapshot(&serialize_snapshot(&bad, &toggle, 3)).unwrap();
    assert!(matches!(
        validate_snapshot_against_registry(&bad_snapshot, &registry()),
        Err(CapabilityError::UnknownCapability(_))
    ));
}
