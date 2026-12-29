use drm_memory::rag::{retrievals_for_entry, RetrievalRecord};
use drm_memory::retention::RetentionPolicy;
use drm_memory::store::MemoryStore;
use drm_memory::transfer::{
    backup_store, export_store, import_store, restore_backup_file, restore_store, MemoryExport,
    EXPORT_FORMAT_VERSION,
};
use drm_memory::types::{ContentType, MemoryEntry, MemoryError, MemoryScope, MemorySource};

fn make_entry(id: &str, scope_id: &str, key: &str, value: &str, updated: u64) -> MemoryEntry {
    let mut e = MemoryEntry::new(
        id,
        MemoryScope::User,
        scope_id,
        key,
        value,
        ContentType::Text,
        MemorySource::Manual,
        updated,
        None,
    )
    .unwrap();
    e.updated_at_unix_ms = updated;
    e
}

#[test]
fn retrieval_record_validation_and_provenance_lookup() {
    assert!(RetrievalRecord::new("r1", "q", vec!["e1".into()], 1).is_ok());
    assert!(RetrievalRecord::new("", "q", vec![], 1).is_err());
    assert!(RetrievalRecord::new("r1", "", vec![], 1).is_err());
    assert!(RetrievalRecord::new("r1", "q", vec!["".into()], 1).is_err());

    let records = vec![
        RetrievalRecord::new("r1", "q1", vec!["e1".into(), "e2".into()], 1).unwrap(),
        RetrievalRecord::new("r2", "q2", vec!["e2".into()], 2).unwrap(),
        RetrievalRecord::new("r3", "q3", vec!["e3".into()], 3).unwrap(),
    ];
    let for_e2 = retrievals_for_entry(&records, "e2");
    assert_eq!(for_e2.len(), 2);
    assert_eq!(for_e2[0].id, "r1");
    assert_eq!(for_e2[1].id, "r2");
    assert!(retrievals_for_entry(&records, "nope").is_empty());
}

#[test]
fn export_import_roundtrip_preserves_entries() {
    let mut store = MemoryStore::in_memory().unwrap();
    store.put(&make_entry("e1", "u1", "k1", "v1", 100)).unwrap();
    store.put(&make_entry("e2", "u1", "k2", "v2", 200)).unwrap();

    let json = export_store(&store, 300).unwrap();
    let export = MemoryExport::from_json(&json).unwrap();
    assert_eq!(export.format_version, EXPORT_FORMAT_VERSION);
    assert_eq!(export.entries.len(), 2);

    let mut restored = MemoryStore::in_memory().unwrap();
    let imported = import_store(&mut restored, &json).unwrap();
    assert_eq!(imported, 2);
    assert_eq!(
        restored.get(MemoryScope::User, "u1", "k1").unwrap().value,
        "v1"
    );
    assert_eq!(
        restored.get(MemoryScope::User, "u1", "k2").unwrap().value,
        "v2"
    );
}

#[test]
fn import_is_fail_closed_on_invalid_data() {
    let mut store = MemoryStore::in_memory().unwrap();
    assert!(import_store(&mut store, "not json").is_err());
    assert!(import_store(&mut store, "{}").is_err());

    // Wrong format version rejects the whole document.
    let json = r#"{"formatVersion":999,"exportedAtUnixMs":0,"entries":[]}"#;
    assert_eq!(
        MemoryExport::from_json(json).unwrap_err(),
        MemoryError::Incompatible
    );

    // Unknown fields are rejected (deny_unknown_fields).
    let json = r#"{"formatVersion":1,"exportedAtUnixMs":0,"entries":[],"extra":1}"#;
    assert!(MemoryExport::from_json(json).is_err());
}

#[test]
fn import_rejects_duplicates_without_partial_writes() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry("e1", "u1", "k1", "existing", 100))
        .unwrap();

    // Export orders by key: "k0" (new) sorts before "k1" (clash), so the
    // clash happens on the SECOND insert. The whole batch must roll back.
    let mut other = MemoryStore::in_memory().unwrap();
    other
        .put(&make_entry("e2", "u1", "k0", "new-first", 100))
        .unwrap();
    other
        .put(&make_entry("e3", "u1", "k1", "clash", 100))
        .unwrap();
    let json = export_store(&other, 0).unwrap();

    assert_eq!(import_store(&mut store, &json), Err(MemoryError::Duplicate));
    assert!(
        store.get(MemoryScope::User, "u1", "k0").is_err(),
        "first entry must be rolled back too"
    );
    assert_eq!(
        store.get(MemoryScope::User, "u1", "k1").unwrap().value,
        "existing",
        "pre-existing entry must be untouched"
    );
}

#[test]
fn failed_restore_preserves_original_contents() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry("orig", "u1", "precious", "original", 100))
        .unwrap();

    // Schema-valid export whose two entries share one id: the second insert
    // fails with Duplicate inside the restore transaction.
    let entry_json = serde_json::to_string(&make_entry("a", "u1", "k1", "new", 100)).unwrap();
    let json = format!(
        "{{\"formatVersion\":1,\"exportedAtUnixMs\":0,\"entries\":[{0},{0}]}}",
        entry_json
    );

    assert_eq!(
        restore_store(&mut store, &json),
        Err(MemoryError::Duplicate)
    );
    assert_eq!(store.count(MemoryScope::User, "u1").unwrap(), 1);
    assert_eq!(
        store
            .get(MemoryScope::User, "u1", "precious")
            .unwrap()
            .value,
        "original",
        "failed restore must preserve original data"
    );
    assert!(store.get(MemoryScope::User, "u1", "k1").is_err());
}

#[test]
fn restore_replaces_all_contents() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry("e1", "u1", "stale", "old", 100))
        .unwrap();

    let mut source = MemoryStore::in_memory().unwrap();
    source
        .put(&make_entry("e2", "u1", "fresh", "new", 100))
        .unwrap();
    let json = export_store(&source, 0).unwrap();

    let n = restore_store(&mut store, &json).unwrap();
    assert_eq!(n, 1);
    assert!(store.get(MemoryScope::User, "u1", "stale").is_err());
    assert!(store.get(MemoryScope::User, "u1", "fresh").is_ok());
}

#[test]
fn backup_and_restore_file_roundtrip() {
    let dir = std::env::temp_dir().join(format!("drm-memory-backup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let live = dir.join("live.db");
    let backup = dir.join("backup.db");
    let restored = dir.join("restored.db");
    for p in [&live, &backup, &restored] {
        let _ = std::fs::remove_file(p);
    }

    {
        let mut store = MemoryStore::open(live.clone()).unwrap();
        store
            .put(&make_entry("e1", "u1", "k", "backup-value", 100))
            .unwrap();
        backup_store(&store, &backup).unwrap();
    }

    restore_backup_file(&backup, &restored).unwrap();
    let store = MemoryStore::open(restored.clone()).unwrap();
    assert_eq!(
        store.get(MemoryScope::User, "u1", "k").unwrap().value,
        "backup-value"
    );

    // Restoring from a non-memory file is refused.
    let bogus = dir.join("bogus.db");
    {
        let db = rusqlite::Connection::open(&bogus).unwrap();
        db.execute("CREATE TABLE t (id INTEGER)", []).unwrap();
    }
    assert!(restore_backup_file(&bogus, &restored).is_err());

    for p in [&live, &backup, &restored, &bogus] {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn retention_ttl_removes_only_expired_entries() {
    let mut store = MemoryStore::in_memory().unwrap();
    store
        .put(&make_entry("e1", "u1", "old", "v", 1_000))
        .unwrap();
    store
        .put(&make_entry("e2", "u1", "new", "v", 100_000))
        .unwrap();

    let policy = RetentionPolicy {
        ttl_ms: Some(10_000),
        max_entries_per_scope: None,
    };
    let removed = policy.apply_ttl(&mut store, 50_000).unwrap();
    assert_eq!(removed, 1);
    assert!(store.get(MemoryScope::User, "u1", "old").is_err());
    assert!(store.get(MemoryScope::User, "u1", "new").is_ok());

    let disabled = RetentionPolicy {
        ttl_ms: None,
        max_entries_per_scope: None,
    };
    assert_eq!(disabled.apply_ttl(&mut store, 999_999).unwrap(), 0);
}

#[test]
fn retention_cap_evicts_least_recently_updated() {
    let mut store = MemoryStore::in_memory().unwrap();
    for i in 0..5 {
        store
            .put(&make_entry(
                &format!("e{i}"),
                "u1",
                &format!("k{i}"),
                "v",
                1_000 + i * 1_000,
            ))
            .unwrap();
    }
    let policy = RetentionPolicy {
        ttl_ms: None,
        max_entries_per_scope: Some(3),
    };
    let removed = policy
        .apply_cap(&mut store, MemoryScope::User, "u1")
        .unwrap();
    assert_eq!(removed, 2);
    assert_eq!(store.count(MemoryScope::User, "u1").unwrap(), 3);
    // The two oldest (k0, k1) are evicted; newest survive.
    assert!(store.get(MemoryScope::User, "u1", "k0").is_err());
    assert!(store.get(MemoryScope::User, "u1", "k1").is_err());
    assert!(store.get(MemoryScope::User, "u1", "k4").is_ok());
}

#[test]
fn retention_cap_converges_in_one_pass_beyond_query_limit() {
    let mut store = MemoryStore::in_memory().unwrap();
    // 1100 entries with strictly increasing update times; excess 1090
    // exceeds the 1024 row query limit, so windowed eviction cannot
    // converge in one pass. The single-statement eviction must.
    for i in 0..1100u64 {
        store
            .put(&make_entry(
                &format!("e{i}"),
                "u1",
                &format!("k{i:04}"),
                "v",
                1_000 + i * 1_000,
            ))
            .unwrap();
    }
    let policy = RetentionPolicy {
        ttl_ms: None,
        max_entries_per_scope: Some(10),
    };
    let removed = policy
        .apply_cap(&mut store, MemoryScope::User, "u1")
        .unwrap();
    assert_eq!(removed, 1090);
    assert_eq!(store.count(MemoryScope::User, "u1").unwrap(), 10);
    // Exactly the 10 newest entries survive, oldest-first eviction.
    assert!(store.get(MemoryScope::User, "u1", "k0000").is_err());
    assert!(store.get(MemoryScope::User, "u1", "k1089").is_err());
    assert!(store.get(MemoryScope::User, "u1", "k1090").is_ok());
    assert!(store.get(MemoryScope::User, "u1", "k1099").is_ok());
}
