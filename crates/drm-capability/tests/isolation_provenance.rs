use drm_capability::{
    verify_pre_resume, verify_provenance, CapabilityError, GpuPolicy, IsolationRequest, JobLimits,
    NetworkPolicy, PreResumeProof, ProvenancePolicy, ProvenanceRecord,
};

fn proof() -> PreResumeProof {
    PreResumeProof {
        token_is_app_container: true,
        expected_sid: "S-1-15-2-1".into(),
        actual_sid: "S-1-15-2-1".into(),
        zero_capabilities: true,
        job_membership: true,
        handle_allowlist_ok: true,
        env_allowlist_ok: true,
        dll_inventory_complete: true,
    }
}

#[test]
fn windows_isolation_contract_verifies_complete_proof_only() {
    let request = IsolationRequest::default();
    let contract = verify_pre_resume(&request, &proof()).unwrap();
    assert_eq!(contract.verified_sid, "S-1-15-2-1");
    assert_eq!(contract.network, NetworkPolicy::Deny);
    assert_eq!(contract.gpu, GpuPolicy::Deny);

    let mut bad = proof();
    bad.actual_sid = "S-1-5-18".into(); // wrong SID
    assert!(matches!(
        verify_pre_resume(&request, &bad),
        Err(CapabilityError::IsolationProofIncomplete(_))
    ));

    let mut no_cap = proof();
    no_cap.zero_capabilities = false;
    assert!(verify_pre_resume(&request, &no_cap).is_err());

    // non-AppContainer request skips the token check but keeps the rest
    let req = IsolationRequest {
        app_container: false,
        ..IsolationRequest::default()
    };
    let mut p = proof();
    p.token_is_app_container = false;
    assert!(verify_pre_resume(&req, &p).is_ok());

    let custom = IsolationRequest {
        job_limits: JobLimits {
            memory_mb: 128,
            max_processes: 1,
            wall_time_sec: 30,
        },
        network: NetworkPolicy::LoopbackOnly,
        gpu: GpuPolicy::Deny,
        ..IsolationRequest::default()
    };
    let contract = verify_pre_resume(&custom, &proof()).unwrap();
    assert_eq!(contract.job_limits.memory_mb, 128);
    assert_eq!(contract.network, NetworkPolicy::LoopbackOnly);
}

#[test]
fn provenance_requires_sha256_shaped_digest_source_and_signature() {
    let record = ProvenanceRecord {
        source: "https://example.com".into(),
        digest: "b".repeat(64),
        signature: Some("sig".into()),
        signed_by: "vendor".into(),
        fetched_at: "2026-12-29T00:00:00Z".into(),
    };
    verify_provenance(&record, &ProvenancePolicy::default(), "demo").unwrap();

    let mut no_sig = record.clone();
    no_sig.signature = None;
    assert!(matches!(
        verify_provenance(&no_sig, &ProvenancePolicy::default(), "demo"),
        Err(CapabilityError::MissingProvenance(_))
    ));

    let mut short_digest = record.clone();
    short_digest.digest = "abc".into();
    assert!(verify_provenance(&short_digest, &ProvenancePolicy::default(), "demo").is_err());

    let mut foreign_source = record.clone();
    foreign_source.source = "https://evil.example".into();
    let policy = ProvenancePolicy {
        require_signature: true,
        allowed_sources: vec!["https://example.com".into()],
    };
    assert!(matches!(
        verify_provenance(&foreign_source, &policy, "demo"),
        Err(CapabilityError::MissingProvenance(_))
    ));
    // signature not required -> allowed when policy says so
    let relaxed = ProvenancePolicy {
        require_signature: false,
        allowed_sources: vec![],
    };
    assert!(verify_provenance(&no_sig, &relaxed, "demo").is_ok());
}
