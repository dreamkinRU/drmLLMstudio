//! CI-only invocation of the actual production launcher with a synthetic DRMF worker.
//! This proves protected stdio transport functionality, NOT real llama inference,
//! release signature provenance or transactional Windows ACL rollback.
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const EXPECTED: &str = "protected stdio fixture";
const BUILD: &str = "drm-stdio-fixture-r1";
const PROMPT: &str = "DRM protected transport smoke";

pub(crate) fn run(root: &Path, worker_sha: [u8; 32], model_sha: [u8; 32]) -> Result<(), String> {
    let scenario = std::env::var("DRM_STDIO_SCENARIO").unwrap_or_else(|_| "all".into());
    if !matches!(scenario.as_str(), "all" | "hardlink" | "external-hardlink" | "inventory" | "post-grant-rw" | "partial-grant" | "worker-digest" | "model-digest" | "precancel" | "build" | "success") {
        return Err("unknown acceptance scenario".into());
    }
    let marker = root.join("rw/stdio-fixture.marker");
    struct Marker(std::path::PathBuf);
    impl Drop for Marker {
        fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
    }
    let mut created = std::fs::OpenOptions::new().write(true).create_new(true)
        .open(&marker).map_err(|e| e.to_string())?;
    created.write_all(b"drm-stdio-test-v1").map_err(|e| e.to_string())?;
    created.sync_all().map_err(|e| e.to_string())?;
    drop(created);
    let _guard = Marker(marker);
    let identity = "drm-worker-stdio-fixture-r1";
    let memory = 512 * 1024 * 1024;
    let timeout = Duration::from_secs(30);

    if scenario == "hardlink" || scenario == "all" {
        // Exercise an actual NTFS alias outside the captured RO inventory.
        // The alias is in the exclusive disposable RW tree, not a system path.
        let alias = root.join("rw/hardlink-fault.marker");
        std::fs::hard_link(root.join("ro/model.gguf"), &alias).map_err(|e| e.to_string())?;
        let rejected = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, worker_sha, model_sha,
            BUILD, PROMPT, 1, 1, || false,
        );
        std::fs::remove_file(&alias).map_err(|e| e.to_string())?;
        match rejected {
            Err(error) if error.contains("hardlink or delete-pending ACL target denied") => (),
            other => return Err(format!("hardlink fault not rejected at ACL capture: {other:?}")),
        }
        println!("production_stdio.hardlink_rejection=pass");
    }

    if scenario == "external-hardlink" || scenario == "all" {
        // Same-volume external hardlink: never mutate a file outside owned staging.
        // The test file is independent of the pinned model, whose handle denies delete sharing.
        let outside = root.parent().ok_or("missing staging parent")?
            .join(format!("drm-r1-external-link-{}", std::process::id()));
        std::fs::create_dir(&outside).map_err(|e| e.to_string())?;
        let target = outside.join("outside-target.bin");
        std::fs::write(&target, b"external link fault").map_err(|e| e.to_string())?;
        let external = root.join("rw/external-link-fault.bin");
        std::fs::hard_link(&target, &external).map_err(|e| e.to_string())?;
        let outside_result = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, worker_sha, model_sha,
            BUILD, PROMPT, 1, 1, || false,
        );
        std::fs::remove_file(&external).map_err(|e| e.to_string())?;
        std::fs::remove_file(&target).map_err(|e| e.to_string())?;
        std::fs::remove_dir(&outside).map_err(|e| e.to_string())?;
        match outside_result {
            Err(error) if error.contains("hardlink or delete-pending ACL target denied") => (),
            other => return Err(format!("external hardlink fault not rejected: {other:?}")),
        }
        println!("production_stdio.external_hardlink_rejection=pass");
    }

    if scenario == "inventory" || scenario == "all" {
        // Inventory fault occurs after native snapshot but before any ACL grant.
        // Retained source handles remain alive across the test.
        let ro = root.join("ro");
        let worker_path = ro.join("drm-llama-worker.exe");
        let model_path = ro.join("model.gguf");
        let worker_guard = super::drm_production_launcher::verify_digest(&worker_path, worker_sha)?;
        let model_guard = super::drm_production_launcher::verify_digest(&model_path, model_sha)?;
        let pin = super::drm_native_file_identity::PinnedLaunchFiles::verify(
            root, &worker_path, &model_path, &worker_guard, &model_guard)?;
        let mut snapshot = super::drm_native_acl_transaction::NativeAclTransaction::capture(root, &pin)?;
        let unexpected = root.join("rw/new-after-snapshot.marker");
        std::fs::write(&unexpected, b"late inventory").map_err(|e| e.to_string())?;
        let rejected_inventory = snapshot.arm();
        std::fs::remove_file(&unexpected).map_err(|e| e.to_string())?;
        match rejected_inventory {
            Err(error) if error.contains("RW inventory changed after ACL snapshot") => (),
            other => return Err(format!("unexpected RW child not rejected: {other:?}")),
        }
        drop(snapshot);
        drop(pin);
        drop(model_guard);
        drop(worker_guard);
        println!("production_stdio.new_rw_inventory_rejection=pass");
    }

    // Dedicated disposable subprocess; never include in "all".
    if scenario == "post-grant-rw" {
        let result = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, worker_sha, model_sha,
            BUILD, PROMPT, 1, 1, || false,
        );
        return Err(format!("post-grant fixture returned instead of aborting: {result:?}"));
    }

    if scenario == "partial-grant" || scenario == "all" {
        super::compile::arm_grant_fault();
        let partial = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, worker_sha, model_sha,
            BUILD, PROMPT, 1, 1, || false,
        ).expect_err("partial grant fault accepted");
        if !partial.contains("R1 injected failure after real grant") {
            return Err(format!("unexpected partial grant failure: {partial}"));
        }
        // The launcher restores and verifies all captured objects before returning
        // this error. Unresolved restoration aborts before this marker.
        println!("production_stdio.partial_grant_rollback=pass");
    }

    if scenario == "worker-digest" || scenario == "all" {
        let mut wrong_worker = worker_sha;
        wrong_worker[0] ^= 0x80;
        let wrong_worker_error = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, wrong_worker, model_sha,
            BUILD, PROMPT, 1, 1, || false,
        ).expect_err("tampered worker digest accepted");
        if !wrong_worker_error.contains("component SHA-256 mismatch") {
            return Err(format!("worker digest rejection was not cryptographic: {wrong_worker_error}"));
        }
        println!("production_stdio.worker_digest_rejection=pass");
    }

    if scenario == "model-digest" || scenario == "all" {
        let mut wrong_model = model_sha;
        wrong_model[0] ^= 0x80;
        let wrong_model_error = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, worker_sha, wrong_model,
            BUILD, PROMPT, 1, 1, || false,
        ).expect_err("tampered model digest accepted");
        if !wrong_model_error.contains("component SHA-256 mismatch") {
            return Err(format!("model digest rejection was not cryptographic: {wrong_model_error}"));
        }
        println!("production_stdio.model_digest_rejection=pass");
    }

    if scenario == "precancel" || scenario == "all" {
        // No dispatch is permitted after a previously observed cancellation.
        let pre_cancelled = super::drm_production_launcher::launch_verified(
            root, identity, memory, Duration::from_secs(8), worker_sha, model_sha,
            BUILD, PROMPT, 1, 1, || true,
        ).expect_err("pre-start cancellation permitted dispatch");
        if !pre_cancelled.contains("exchange cancelled or expired") {
            return Err(format!("unexpected cancellation result: {pre_cancelled}"));
        }
        println!("production_stdio.precancel_rejection=pass");
    }

    if scenario == "build" || scenario == "all" {
        // The test worker must not be trusted merely because it self-reports
        // some build. Incompatible build negotiation must fail before Generate.
        let wrong_build = super::drm_production_launcher::launch_verified(
            root, identity, memory, Duration::from_secs(8), worker_sha, model_sha,
            "untrusted-build", PROMPT, 1, 1, || false,
        ).expect_err("wrong build accepted");
        if !wrong_build.contains("Negotiation") {
            return Err(format!("wrong build did not fail negotiation: {wrong_build}"));
        }
        println!("production_stdio.build_rejection=pass");
    }

    if scenario == "success" || scenario == "all" {
        let actual = super::drm_production_launcher::launch_verified(
            root, identity, memory, timeout, worker_sha, model_sha,
            BUILD, PROMPT, 1, 1, || false,
        )?;
        if actual != EXPECTED { return Err("invalid protected stdio output".into()); }
        // launch_verified returns only after successful full Job/scope exit.
        println!("production_stdio.scope_exit=pass");
        println!("production_stdio.result=pass");
    }
    Ok(())
}
