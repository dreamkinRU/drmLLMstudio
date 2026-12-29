use drm_capability::{CapabilityError, Journal, JournalEvent};

#[test]
fn journal_appends_with_monotonic_chain_and_verifies() {
    let mut journal = Journal::new();
    assert_eq!(journal.head_seq(), 0);
    let e1 = journal.append(JournalEvent::FullAccessRequested {
        by: "alice".into(),
        reason: "r".into(),
    });
    let e2 = journal.append(JournalEvent::GrantIssued {
        grant_id: "g1".into(),
        capability_id: "fs.read".into(),
    });
    assert_eq!(e1.seq, 1);
    assert_eq!(e2.seq, 2);
    assert_eq!(e2.prev_hash, e1.hash);
    assert_ne!(e1.hash, e2.hash);
    journal.verify().unwrap();
}

#[test]
fn journal_detects_tampering() {
    let mut journal = Journal::new();
    journal.append(JournalEvent::GrantIssued {
        grant_id: "g1".into(),
        capability_id: "fs.read".into(),
    });
    journal.append(JournalEvent::GrantRevoked {
        grant_id: "g1".into(),
    });
    assert!(journal.verify().is_ok());

    // rebuild a tampered copy: rewrite the first event but keep its hash
    let mut raw = serde_json::to_value(&journal).unwrap();
    raw["entries"][0]["event"]["data"]["grant_id"] = "g0".into();
    let tampered: Journal = serde_json::from_value(raw).unwrap();
    assert!(matches!(
        tampered.verify(),
        Err(CapabilityError::InvalidJournalChain(1))
    ));

    // dropping an entry also breaks the chain
    let mut raw = serde_json::to_value(&journal).unwrap();
    raw["entries"].as_array_mut().unwrap().remove(0);
    let truncated: Journal = serde_json::from_value(raw).unwrap();
    assert!(truncated.verify().is_err());
}
