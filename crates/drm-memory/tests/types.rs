use drm_memory::types::{
    ContentType, MemoryEntry, MemoryError, MemoryScope, MemorySource, Provenance,
};

fn entry(id: &str, scope: MemoryScope, scope_id: &str, key: &str) -> MemoryEntry {
    MemoryEntry::new(
        id,
        scope,
        scope_id,
        key,
        "value",
        ContentType::Text,
        MemorySource::Manual,
        1_000,
        None,
    )
    .unwrap()
}

#[test]
fn memory_contract_covers_user_project_agent_scopes() {
    for scope in [MemoryScope::User, MemoryScope::Project, MemoryScope::Agent] {
        let e = entry("e1", scope, "owner", "k");
        assert_eq!(e.scope, scope);
        assert_eq!(e.scope_id, "owner");
        assert_eq!(e.revision, 1);
        assert_eq!(e.provenance, None);
    }
    assert_eq!(MemoryScope::User.as_str(), "user");
    assert_eq!(MemoryScope::Project.as_str(), "project");
    assert_eq!(MemoryScope::Agent.as_str(), "agent");
}

#[test]
fn invalid_entries_are_rejected() {
    assert!(MemoryEntry::new(
        "",
        MemoryScope::User,
        "o",
        "k",
        "v",
        ContentType::Text,
        MemorySource::Manual,
        0,
        None
    )
    .is_err());
    assert!(MemoryEntry::new(
        "e1",
        MemoryScope::User,
        "",
        "k",
        "v",
        ContentType::Text,
        MemorySource::Manual,
        0,
        None
    )
    .is_err());
    assert!(MemoryEntry::new(
        "e1",
        MemoryScope::User,
        "o",
        "",
        "v",
        ContentType::Text,
        MemorySource::Manual,
        0,
        None
    )
    .is_err());
    assert!(MemoryEntry::new(
        "e1",
        MemoryScope::User,
        "o",
        "k",
        &"x".repeat(1024 * 1024 + 1),
        ContentType::Text,
        MemorySource::Manual,
        0,
        None
    )
    .is_err());
    assert!(MemoryEntry::new(
        "e1",
        MemoryScope::User,
        "o",
        "k\n",
        "v",
        ContentType::Text,
        MemorySource::Manual,
        0,
        None
    )
    .is_err());
}

#[test]
fn provenance_records_source_documents_without_fabrication() {
    let p = Provenance::new(vec!["doc1".into(), "doc2".into()], 123, "importer").unwrap();
    assert_eq!(p.source_document_ids.len(), 2);
    assert_eq!(p.generator, "importer");

    assert!(Provenance::new(vec![], 0, "").is_err());
    assert!(Provenance::new(vec!["".into()], 0, "g").is_err());
    assert!(Provenance::new((0..65).map(|i| format!("doc{i}")).collect(), 0, "g").is_err());
}

#[test]
fn entry_with_provenance_roundtrips_through_json() {
    let mut e = entry("e1", MemoryScope::Project, "p1", "k");
    e.provenance = Some(Provenance::new(vec!["doc1".into()], 5, "rag").unwrap());
    let json = serde_json::to_string(&e).unwrap();
    let back: MemoryEntry = serde_json::from_str(&json).unwrap();
    assert_eq!(e, back);
}

#[test]
fn scope_key_identity_is_scope_qualified() {
    let a = entry("e1", MemoryScope::User, "u1", "k");
    let b = entry("e2", MemoryScope::Project, "u1", "k");
    assert_ne!(a.scope_key(), b.scope_key());
}

#[test]
fn content_type_and_source_have_stable_wire_names() {
    assert_eq!(ContentType::Text.as_str(), "text");
    assert_eq!(ContentType::Document.as_str(), "document");
    assert_eq!(ContentType::Code.as_str(), "code");
    assert_eq!(MemorySource::Manual.as_str(), "manual");
    assert_eq!(MemorySource::Imported.as_str(), "imported");
    assert_eq!(MemorySource::Inferred.as_str(), "inferred");
}

#[test]
fn error_conversion_from_shared_crates_preserves_category() {
    let err: MemoryError = drm_storage::StorageError::Missing.into();
    assert_eq!(err, MemoryError::Missing);
    let err: MemoryError = drm_storage::StorageError::Conflict.into();
    assert_eq!(err, MemoryError::Conflict);
    let err: MemoryError = drm_contracts::ContractError::UnsupportedVersion.into();
    assert_eq!(err, MemoryError::Incompatible);
}
