use drm_memory::store::MemoryStore;
use drm_memory::types::{ContentType, MemoryEntry, MemoryError, MemoryScope, MemorySource};
use drm_memory::ContentType as CT;

fn make_entry(id: &str, scope: MemoryScope, scope_id: &str, key: &str, value: &str) -> MemoryEntry {
    MemoryEntry::new(
        id,
        scope,
        scope_id,
        key,
        value,
        CT::Text,
        MemorySource::Manual,
        1_000,
        None,
    )
    .unwrap()
}

#[test]
fn put_get_delete_roundtrip_per_scope() {
    let mut store = MemoryStore::in_memory().unwrap();
    for scope in [MemoryScope::User, MemoryScope::Project, MemoryScope::Agent] {
        let e = make_entry("e1", scope, "owner", "key1", "hello");
        store.put(&e).unwrap();
        let fetched = store.get(scope, "owner", "key1").unwrap();
        assert_eq!(fetched.value, "hello");
        assert_eq!(fetched.scope, scope);
        assert_eq!(fetched.revision, 1);
        assert!(store.delete(scope, "owner", "key1").unwrap());
        assert!(!store.delete(scope, "owner", "key1").unwrap());
        assert_eq!(
            store.get(scope, "owner", "key1").unwrap_err(),
            MemoryError::Missing
        );
    }
}

#[test]
fn duplicate_scope_key_and_id_are_rejected() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry("e1", MemoryScope::User, "u1", "k", "v1"))
        .unwrap();
    // Same (scope, scope_id, key) with a different id -> Duplicate.
    assert_eq!(
        store.put(&make_entry("e2", MemoryScope::User, "u1", "k", "v2")),
        Err(MemoryError::Duplicate)
    );
    // Same id in another scope -> Duplicate (primary key).
    assert_eq!(
        store.put(&make_entry("e1", MemoryScope::Project, "p1", "k", "v2")),
        Err(MemoryError::Duplicate)
    );
    // Same key in a different scope is allowed.
    assert!(store
        .put(&make_entry("e3", MemoryScope::Project, "p1", "k", "v2"))
        .is_ok());
}

#[test]
fn scopes_are_isolated_from_each_other() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry(
            "e1",
            MemoryScope::User,
            "same-id",
            "k",
            "user-value",
        ))
        .unwrap();
    store
        .put(&make_entry(
            "e2",
            MemoryScope::Agent,
            "same-id",
            "k",
            "agent-value",
        ))
        .unwrap();
    assert_eq!(
        store.get(MemoryScope::User, "same-id", "k").unwrap().value,
        "user-value"
    );
    assert_eq!(
        store.get(MemoryScope::Agent, "same-id", "k").unwrap().value,
        "agent-value"
    );
}

#[test]
fn optimistic_concurrency_update_detects_conflicts() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry("e1", MemoryScope::User, "u1", "k", "v1"))
        .unwrap();

    // Wrong expected revision -> Conflict.
    assert_eq!(
        store.update(MemoryScope::User, "u1", "k", 99, "v2", 2_000),
        Err(MemoryError::Conflict)
    );
    // Missing entry -> Missing.
    assert_eq!(
        store.update(MemoryScope::User, "u1", "nope", 1, "v2", 2_000),
        Err(MemoryError::Missing)
    );
    // Correct revision -> updated, revision incremented.
    let updated = store
        .update(MemoryScope::User, "u1", "k", 1, "v2", 2_000)
        .unwrap();
    assert_eq!(updated.value, "v2");
    assert_eq!(updated.revision, 2);
    assert_eq!(updated.updated_at_unix_ms, 2_000);
    assert_eq!(updated.created_at_unix_ms, 1_000, "creation time preserved");
}

#[test]
fn history_search_is_case_insensitive_and_scoped() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry(
            "e1",
            MemoryScope::User,
            "u1",
            "Rust-Notes",
            "Systems Programming",
        ))
        .unwrap();
    store
        .put(&make_entry(
            "e2",
            MemoryScope::User,
            "u1",
            "recipes",
            "Cooking",
        ))
        .unwrap();
    store
        .put(&make_entry(
            "e3",
            MemoryScope::Project,
            "u1",
            "rust",
            "project stuff",
        ))
        .unwrap();

    let hits = store.search(MemoryScope::User, "u1", "rust", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "e1");

    let hits = store
        .search(MemoryScope::User, "u1", "PROGRAMMING", 10)
        .unwrap();
    assert_eq!(hits.len(), 1);

    // Project scope does not leak user entries.
    let hits = store
        .search(MemoryScope::Project, "u1", "rust", 10)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "e3");

    assert!(store.search(MemoryScope::User, "u1", "", 10).is_err());
}

#[test]
fn list_is_bounded_and_ordered_by_key() {
    let mut store = MemoryStore::in_memory().unwrap();
    for i in 0..10 {
        store
            .put(&make_entry(
                &format!("e{i}"),
                MemoryScope::User,
                "u1",
                &format!("key{:02}", 9 - i),
                "v",
            ))
            .unwrap();
    }
    let entries = store.list(MemoryScope::User, "u1", 5).unwrap();
    assert_eq!(entries.len(), 5);
    assert_eq!(entries[0].key, "key00");
    assert_eq!(entries[4].key, "key04");
    assert_eq!(store.count(MemoryScope::User, "u1").unwrap(), 10);
    assert!(store.list(MemoryScope::User, "u1", 0).is_err());
    assert!(store.list(MemoryScope::User, "u1", 1025).is_err());
}

#[test]
fn persistence_survives_reopen() {
    let dir = std::env::temp_dir().join(format!("drm-memory-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("memory.db");
    let _ = std::fs::remove_file(&path);

    {
        let mut store = MemoryStore::open(path.clone()).unwrap();
        store
            .put(&make_entry("e1", MemoryScope::User, "u1", "k", "durable"))
            .unwrap();
    }
    {
        let store = MemoryStore::open(path.clone()).unwrap();
        let entry = store.get(MemoryScope::User, "u1", "k").unwrap();
        assert_eq!(entry.value, "durable");
    }
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn foreign_database_is_rejected() {
    let dir = std::env::temp_dir().join(format!("drm-memory-foreign-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("foreign.db");
    let _ = std::fs::remove_file(&path);

    // Create a non-memory SQLite database.
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute("CREATE TABLE unrelated (id INTEGER)", [])
            .unwrap();
    }
    assert!(matches!(
        MemoryStore::open(path.clone()),
        Err(MemoryError::Incompatible)
    ));
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rag_retrievals_are_recorded_and_listed() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .record_retrieval("r1", "what is rust", &["e1".into(), "e2".into()], 100)
        .unwrap();
    store
        .record_retrieval("r2", "second query", &["e3".into()], 200)
        .unwrap();

    let records = store.list_retrievals(10).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].id, "r2", "newest first");
    assert_eq!(records[1].id, "r1");
    assert_eq!(
        records[1].entry_ids,
        vec!["e1".to_string(), "e2".to_string()]
    );

    assert!(store.record_retrieval("", "q", &[], 0).is_err());
    assert!(store.record_retrieval("r3", "", &[], 0).is_err());
}

#[test]
fn delete_older_than_supports_retention() {
    let mut store = MemoryStore::in_memory().unwrap();
    let mut old = make_entry("e1", MemoryScope::User, "u1", "old", "v");
    old.updated_at_unix_ms = 100;
    store.put(&old).unwrap();
    let mut new = make_entry("e2", MemoryScope::User, "u1", "new", "v");
    new.updated_at_unix_ms = 5_000;
    store.put(&new).unwrap();

    let removed = store.delete_older_than(1_000).unwrap();
    assert_eq!(removed, 1);
    assert_eq!(store.count(MemoryScope::User, "u1").unwrap(), 1);
    assert!(store.get(MemoryScope::User, "u1", "new").is_ok());
}

#[test]
fn content_types_are_stored_and_recovered() {
    let mut store = MemoryStore::in_memory().unwrap();
    for (id, ct) in [
        ("e1", ContentType::Text),
        ("e2", ContentType::Document),
        ("e3", ContentType::Code),
    ] {
        let mut e = make_entry(id, MemoryScope::User, "u1", id, "v");
        e.content_type = ct;
        store.put(&e).unwrap();
    }
    assert_eq!(
        store
            .get(MemoryScope::User, "u1", "e2")
            .unwrap()
            .content_type,
        ContentType::Document
    );
    assert_eq!(
        store
            .get(MemoryScope::User, "u1", "e3")
            .unwrap()
            .content_type,
        ContentType::Code
    );
}

#[test]
fn search_treats_like_wildcards_literally() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry(
            "e1",
            MemoryScope::User,
            "u1",
            "percent",
            "100% coverage",
        ))
        .unwrap();
    store
        .put(&make_entry(
            "e2",
            MemoryScope::User,
            "u1",
            "plain",
            "100x coverage",
        ))
        .unwrap();
    store
        .put(&make_entry(
            "e3",
            MemoryScope::User,
            "u1",
            "a_b",
            "underscore",
        ))
        .unwrap();
    store
        .put(&make_entry("e4", MemoryScope::User, "u1", "axb", "other"))
        .unwrap();

    // "%" must be matched literally, not as a wildcard.
    let hits = store.search(MemoryScope::User, "u1", "100%", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "e1");

    // "_" must be matched literally, not as a single-char wildcard.
    let hits = store.search(MemoryScope::User, "u1", "a_b", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "e3");
}

#[test]
fn corrupt_provenance_json_is_incompatible_not_silently_dropped() {
    let dir = std::env::temp_dir().join(format!("drm-memory-corrupt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("memory.db");
    let _ = std::fs::remove_file(&path);

    {
        let mut store = MemoryStore::open(path.clone()).unwrap();
        let mut entry = make_entry("e1", MemoryScope::User, "u1", "k", "v");
        entry.provenance =
            Some(drm_memory::types::Provenance::new(vec!["doc1".into()], 1, "rag").unwrap());
        store.put(&entry).unwrap();
    }
    // Corrupt the JSON column behind the store's back.
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute(
            "UPDATE memory_entries SET provenance_json='not-json' WHERE id='e1'",
            [],
        )
        .unwrap();
    }
    {
        let store = MemoryStore::open(path.clone()).unwrap();
        assert_eq!(
            store.get(MemoryScope::User, "u1", "k").unwrap_err(),
            MemoryError::Incompatible,
            "corrupt provenance must fail closed"
        );
    }
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_retrieval_json_is_incompatible_not_empty_record() {
    let dir = std::env::temp_dir().join(format!("drm-memory-corrupt-r-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("memory.db");
    let _ = std::fs::remove_file(&path);

    {
        let mut store = MemoryStore::open(path.clone()).unwrap();
        store
            .record_retrieval("r1", "query", &["e1".into()], 100)
            .unwrap();
    }
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute(
            "UPDATE rag_retrievals SET entry_ids_json='junk' WHERE id='r1'",
            [],
        )
        .unwrap();
    }
    {
        let store = MemoryStore::open(path.clone()).unwrap();
        assert_eq!(
            store.list_retrievals(10).unwrap_err(),
            MemoryError::Incompatible,
            "corrupt retrieval record must fail closed"
        );
    }
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&dir);
}
