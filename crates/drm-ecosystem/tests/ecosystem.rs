use drm_ecosystem::*;
use std::io::Write;

fn fixture_manifest(dir: &std::path::Path, revision: &str) -> RunManifest {
    let exe = dir.join("drmLLMstudio.exe");
    let mut f = std::fs::File::create(&exe).unwrap();
    f.write_all(b"fake-exe").unwrap();
    let sha = sha256_file(&exe).unwrap();
    RunManifest {
        schema: 1,
        project: PROJECT_ID.to_string(),
        revision: revision.to_string(),
        profile: "production".to_string(),
        outputs: vec![ManifestOutput {
            name: "drmLLMstudio.exe".into(),
            path: "drmLLMstudio.exe".into(),
            sha256: sha,
            size_bytes: 8,
        }],
        created_unix_ms: 1767000000000,
    }
}

#[test]
fn discovery_finds_portable_builder() {
    let dir = std::env::temp_dir().join(format!("drm-eco-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("drmBuildManager")).unwrap();
    std::fs::write(
        dir.join("drmBuildManager").join("drmBuildManager.exe"),
        b"MZ",
    )
    .unwrap();
    std::fs::write(dir.join("drmBuildManager").join("version.txt"), "v0.1.29").unwrap();
    let info = discover_builder(&dir);
    assert!(info.available);
    assert!(is_compatible(&info.version).is_ok());
    let missing = discover_builder(&dir.join("nope"));
    assert!(!missing.available);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_compatibility_gate() {
    assert!(is_compatible("v0.1.29").is_ok());
    assert!(is_compatible("0.2.0").is_ok());
    assert!(is_compatible("v0.1.28").is_err());
    assert!(is_compatible("garbage").is_err());
}

#[test]
fn revision_validation() {
    assert!(Revision::new("a".repeat(40).as_str()).is_ok());
    assert!(Revision::new("xyz").is_err());
    assert!(Revision::new(&"a".repeat(39)).is_err());
}

#[test]
fn run_manifest_verifies_hash_and_revision() {
    let dir = std::env::temp_dir().join(format!("drm-eco-manifest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rev = Revision::new(&"b".repeat(40)).unwrap();
    let manifest = fixture_manifest(&dir, rev.as_str());
    assert!(verify_run_manifest(&manifest, &rev, &dir).is_ok());
    // чужая revision
    let other = Revision::new(&"c".repeat(40)).unwrap();
    assert_eq!(
        verify_run_manifest(&manifest, &other, &dir),
        Err(EcosystemError::ManifestMismatch)
    );
    // битый output
    std::fs::write(dir.join("drmLLMstudio.exe"), b"tampered").unwrap();
    assert!(matches!(
        verify_run_manifest(&manifest, &rev, &dir),
        Err(EcosystemError::OutputHashMismatch(_))
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn launch_contract_and_artifacts_paths() {
    let rev = Revision::new(&"a".repeat(40)).unwrap();
    let req = build_request(&rev, BuildProfile::Fast);
    assert_eq!(req.project, PROJECT_ID);
    assert_eq!(req.revision, rev.as_str());
    let p = build_artifacts_dir(std::path::Path::new("/rel"), &rev, BuildProfile::Production);
    assert!(p.ends_with("production"));
}
