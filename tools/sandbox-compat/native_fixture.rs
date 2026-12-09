//! CI-only fixed native canary. No user paths, commands or model parsing.
use std::{fs, path::Path, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use std::os::windows::fs::MetadataExt;
use crate::{BackendKind, ResourceLimits, Sandbox, Stdio};
use crate::filesystem::FilesystemPlan;
use super::{build_state, spawn};

const FIXTURE_NAME: &str = "drm-sandbox-fixture.exe";
const MARKER: &[u8] = b"drm-native-canary-v1";

fn err(e: impl std::fmt::Display) -> String { e.to_string() }

fn no_reparse(path: &Path) -> Result<(), String> {
    for ancestor in path.ancestors() {
        let info = fs::symlink_metadata(ancestor).map_err(err)?;
        if info.file_attributes() & 0x400 != 0 {
            return Err("fixture path contains a reparse point".into());
        }
    }
    Ok(())
}

fn wait_scope(child: &mut crate::SandboxChild, duration: Duration)
    -> Result<Option<std::process::ExitStatus>, String>
{
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait_scope().map_err(err)? {
            return Ok(Some(status));
        }
        if start.elapsed() >= duration { return Ok(None); }
        std::thread::sleep(Duration::from_millis(20));
    }
}

// This is not a launch API for production. It is compiled only in a dedicated
// CI executable and only copies that same fixed executable.
pub(crate) fn run() -> Result<(), String> {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        return Err("native fixture restricted to hosted engineering CI".into());
    }
    let exe = std::env::current_exe().map_err(err)?;
    if exe.file_name().and_then(|n| n.to_str()) != Some(FIXTURE_NAME) {
        return Err("unexpected fixture executable identity".into());
    }
    let temp = std::env::temp_dir();
    if !temp.is_absolute() { return Err("non-absolute temp directory".into()); }
    no_reparse(&temp)?;
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_nanos();
    let identity = format!("drm-ci-{}-{nonce:032x}", std::process::id());
    let root = temp.join(&identity);
    fs::create_dir(&root).map_err(err)?; // exclusively created, never reuse existing tree
    let result = run_owned(&root, &exe, &identity);
    let cleanup = fs::remove_dir_all(&root).map_err(err);
    match (result, cleanup) {
        (Ok(()), Ok(())) => { println!("fixture.cleanup=pass"); Ok(()) }
        (Err(e), Ok(())) => Err(e),
        (Ok(()), Err(e)) => Err(format!("fixture directory cleanup failed: {e}")),
        (Err(e), Err(c)) => Err(format!("{e}; fixture directory cleanup failed: {c}")),
    }
}

fn run_owned(root: &Path, exe: &Path, identity: &str) -> Result<(), String> {
    let workspace = root.join("rw");
    let readonly = root.join("ro");
    let outside = root.join("outside");
    for path in [&workspace, &readonly, &outside] {
        fs::create_dir(path).map_err(err)?;
        no_reparse(path)?;
    }
    let copy = readonly.join(FIXTURE_NAME);
    let ro = readonly.join("marker.txt");
    let deny = outside.join("marker.txt");
    fs::copy(exe, &copy).map_err(err)?;
    // Verify same-job build bytes after copying. Not a signed production manifest.
    if fs::read(exe).map_err(err)? != fs::read(&copy).map_err(err)? {
        return Err("fixture copy mismatch".into());
    }
    for path in [&ro, &deny] {
        fs::write(path, MARKER).map_err(err)?;
        if fs::read(path).map_err(err)? != MARKER {
            return Err("host positive control failed".into());
        }
        fs::OpenOptions::new().write(true).open(path).map_err(err)?;
    }
    let plan = FilesystemPlan::compile(&workspace, &[readonly], &[]).map_err(err)?;
    // Only the two exclusive sibling roots are granted; the outside root and
    // all system directories remain untouched.
    let state = build_state(identity, &plan).map_err(err)?;
    let profile = state.profile.clone();
    let sandbox = Sandbox::new(workspace.clone(), plan, BackendKind::AppContainer,
        identity.into(), ResourceLimits { max_processes: Some(1), max_memory: Some(128 * 1024 * 1024) },
        Some(Duration::from_secs(10)), Some(state));

    let result = (|| {
        let mut child = spawn::spawn(&sandbox, copy.into(), vec!["--fixture-child".into()],
            true, Default::default(), Vec::new(), Some(workspace.clone()),
            Stdio::Null, Stdio::Null, Stdio::Null).map_err(|e| format!("fixture spawn: {e}"))?;
        // The patched spawn path independently checks token SID, zero capabilities
        // and exact Job membership before ResumeThread.
        println!("fixture.pre_resume=pass");
        let outcome = wait_scope(&mut child, Duration::from_secs(10));
        let status = match outcome {
            Ok(Some(status)) => status,
            other => {
                let kill = child.kill();
                let reaped = wait_scope(&mut child, Duration::from_secs(5));
                if !matches!(reaped, Ok(Some(_))) {
                    // Fail hard on the disposable runner rather than clean paths
                    // or claim release of a still-live scope.
                    eprintln!("fixture scope cleanup unresolved: {kill:?}; {reaped:?}");
                    std::process::abort();
                }
                return Err(format!("fixture timed out or scope query failed: {other:?}"));
            }
        };
        println!("fixture.scope_exit=pass");
        if !status.success() {
            return Err(format!("fixture child failed, exit code {:?}", status.code()));
        }
        if fs::read(workspace.join("written.txt")).map_err(err)? != MARKER
            || fs::read(&ro).map_err(err)? != MARKER
            || fs::read(&deny).map_err(err)? != MARKER {
            return Err("host postcondition mismatch".into());
        }
        println!("fixture.read_write=pass");
        println!("fixture.read_only=pass");
        println!("fixture.outside_denied=pass");
        println!("fixture.environment_canary_absent=pass");
        Ok(())
    })();
    // Child is gone on normal/failed test return. Explicit deletion is checked;
    // upstream Drop will also attempt best-effort deletion.
    let deleted = profile.delete().map_err(err);
    drop(sandbox);
    match (result, deleted) {
        (Ok(()), Ok(_)) => { println!("fixture.profile_delete=pass"); Ok(()) }
        (Err(e), Ok(_)) => Err(e),
        (Ok(()), Err(e)) => Err(format!("profile deletion failed: {e}")),
        (Err(e), Err(d)) => Err(format!("{e}; profile deletion failed: {d}")),
    }
}
