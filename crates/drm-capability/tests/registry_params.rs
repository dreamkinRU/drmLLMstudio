use drm_capability::{
    audit_registry, validate_params, Capability, CapabilityError, CapabilityKind, ParamSchema,
    ParamType, ParamValue, Registry, Scope, ScopeSet,
};
use std::collections::BTreeMap;

fn capability(id: &str, scopes: ScopeSet, dangerous: bool) -> Capability {
    Capability {
        id: id.to_string(),
        kind: CapabilityKind::Tool,
        description: format!("{id} capability"),
        scopes,
        params: Vec::new(),
        dangerous,
    }
}

#[test]
fn registry_is_deny_default_and_rejects_duplicates_and_bad_ids() {
    let mut registry = Registry::new();
    assert!(registry.get("fs.read").is_none());
    assert!(matches!(
        registry.require("fs.read"),
        Err(CapabilityError::UnknownCapability(_))
    ));
    registry
        .register(capability("fs.read", ScopeSet::single(Scope::Read), false))
        .unwrap();
    assert!(matches!(
        registry.register(capability("fs.read", ScopeSet::single(Scope::Read), false)),
        Err(CapabilityError::DuplicateCapability(_))
    ));
    assert!(matches!(
        registry.register(capability("Bad Id!", ScopeSet::single(Scope::Read), false)),
        Err(CapabilityError::InvalidId(_))
    ));
    assert!(matches!(
        registry.register(capability("exec.run", ScopeSet::new(), true)),
        Err(CapabilityError::InvalidManifest(_))
    ));
    assert_eq!(registry.len(), 1);
}

#[test]
fn scope_subset_check_denies_undeclared_scopes() {
    let mut registry = Registry::new();
    registry
        .register(capability("fs.read", ScopeSet::single(Scope::Read), false))
        .unwrap();
    registry
        .check_scopes("fs.read", &ScopeSet::single(Scope::Read))
        .unwrap();
    assert!(matches!(
        registry.check_scopes(
            "fs.read",
            &ScopeSet::from_scopes([Scope::Read, Scope::Write])
        ),
        Err(CapabilityError::DeniedByPolicy(_))
    ));
}

#[test]
fn audit_flags_scopeless_and_dangerous_capabilities() {
    let mut registry = Registry::new();
    registry
        .register(capability("plain", ScopeSet::new(), false))
        .unwrap();
    registry
        .register(capability(
            "exec.run",
            ScopeSet::single(Scope::Execute),
            true,
        ))
        .unwrap();
    let findings = audit_registry(&registry);
    assert!(findings
        .iter()
        .any(|f| f.capability == "plain" && f.message.contains("no scopes")));
    assert!(findings
        .iter()
        .any(|f| f.capability == "exec.run" && f.message.contains("explicit grant")));
}

fn schema() -> Vec<ParamSchema> {
    vec![
        ParamSchema {
            name: "path".into(),
            kind: ParamType::Path,
            required: true,
            default: None,
        },
        ParamSchema {
            name: "mode".into(),
            kind: ParamType::Enum(vec!["fast".into(), "safe".into()]),
            required: false,
            default: Some(ParamValue::String("safe".into())),
        },
        ParamSchema {
            name: "limit".into(),
            kind: ParamType::Integer,
            required: false,
            default: Some(ParamValue::Integer(10)),
        },
        ParamSchema {
            name: "verbose".into(),
            kind: ParamType::Boolean,
            required: false,
            default: None,
        },
    ]
}

fn args(pairs: &[(&str, ParamValue)]) -> drm_capability::TypedParams {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect::<BTreeMap<_, _>>()
}

#[test]
fn typed_params_validate_types_defaults_and_reject_unknown() {
    let ok = validate_params(
        &schema(),
        &args(&[("path", ParamValue::String("docs/readme.md".into()))]),
    )
    .unwrap();
    assert_eq!(ok.get("mode"), Some(&ParamValue::String("safe".into())));
    assert_eq!(ok.get("limit"), Some(&ParamValue::Integer(10)));
    assert!(!ok.contains_key("verbose"));

    assert!(matches!(
        validate_params(&schema(), &args(&[])),
        Err(CapabilityError::InvalidParams(_))
    ));
    assert!(matches!(
        validate_params(
            &schema(),
            &args(&[("path", ParamValue::String("../escape".into()))])
        ),
        Err(CapabilityError::InvalidParams(_))
    ));
    assert!(matches!(
        validate_params(
            &schema(),
            &args(&[
                ("path", ParamValue::String("a/b".into())),
                ("mode", ParamValue::String("turbo".into())),
            ])
        ),
        Err(CapabilityError::InvalidParams(_))
    ));
    assert!(matches!(
        validate_params(
            &schema(),
            &args(&[
                ("path", ParamValue::String("a/b".into())),
                ("limit", ParamValue::Boolean(true)),
            ])
        ),
        Err(CapabilityError::InvalidParams(_))
    ));
    assert!(matches!(
        validate_params(
            &schema(),
            &args(&[
                ("path", ParamValue::String("a/b".into())),
                ("extra", ParamValue::Boolean(true)),
            ])
        ),
        Err(CapabilityError::InvalidParams(_))
    ));
}
