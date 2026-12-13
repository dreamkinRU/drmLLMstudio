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
pub(crate) fn run() -> Result<(), String> { run_mode(false) }

pub(crate) fn run_reference() -> Result<(), String> { run_mode(true) }

fn run_mode(reference: bool) -> Result<(), String> {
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
    let result = run_owned(&root, &exe, &identity, reference);
    let cleanup = fs::remove_dir_all(&root).map_err(err);
    match (result, cleanup) {
        (Ok(()), Ok(())) => { println!("fixture.cleanup=pass"); Ok(()) }
        (Err(e), Ok(())) => Err(e),
        (Ok(()), Err(e)) => Err(format!("fixture directory cleanup failed: {e}")),
        (Err(e), Err(c)) => Err(format!("{e}; fixture directory cleanup failed: {c}")),
    }
}

fn run_owned(root: &Path, exe: &Path, identity: &str, reference: bool) -> Result<(), String> {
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
    if reference {
        let staged = exe.parent().ok_or("missing stage directory")?;
        for (name, limit, exact) in [
            ("drm-llama-reference.exe", 128 * 1024 * 1024u64, false),
            ("reference.gguf", 1_185_376u64, true),
        ] {
            let from = staged.join(name);
            no_reparse(&from)?;
            let info = fs::symlink_metadata(&from).map_err(err)?;
            if !info.is_file() || info.len() == 0 || info.len() > limit ||
                (exact && info.len() != limit) {
                return Err("invalid staged reference file".into());
            }
            let to = readonly.join(name);
            fs::copy(&from, &to).map_err(err)?;
            if fs::read(&from).map_err(err)? != fs::read(&to).map_err(err)? {
                return Err("reference staging mismatch".into());
            }
        }
    }
    let plan = FilesystemPlan::compile(&workspace, &[readonly.clone()], &[]).map_err(err)?;
    // Only the two exclusive sibling roots are granted; the outside root and
    // all system directories remain untouched.
    let state = build_state(identity, &plan).map_err(err)?;
    let profile = state.profile.clone();
    let sandbox = Sandbox::new(workspace.clone(), plan, BackendKind::AppContainer,
        identity.into(), ResourceLimits { max_processes: Some(1), max_memory: Some(if reference { 512 * 1024 * 1024 } else { 128 * 1024 * 1024 }) },
        Some(Duration::from_secs(10)), Some(state));

    let result = (|| {
        let mut child = spawn::spawn(&sandbox, copy.clone().into(), vec!["--fixture-child".into()],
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
        if reference {
            // Complete the ordinary native access checks first, then use the
            // exact same profile to run the fixed same-job reference worker.
            drop(child);
            reference_inference(&sandbox, &workspace, &readonly)?;
            framed_inference(&sandbox, &workspace, &readonly, exe)?;
        }
        Ok(())
    })();
    // Emergency tests run before profile deletion. Each scenario must prove
    // Job-wide quiescence rather than only termination of the root process.
    let emergency = if result.is_ok() {
        emergency_scenarios(&sandbox, &copy, &workspace)
    } else { Ok(()) };
    let result = result.and(emergency);
    // Release the sandbox's profile ownership before attempting explicit
    // deletion. The test still checks the deletion result independently.
    drop(sandbox);
    let deleted = profile.delete().map_err(err);
    match (result, deleted) {
        (Ok(()), Ok(_)) => { println!("fixture.profile_delete=pass"); Ok(()) }
        (Err(e), Ok(_)) => Err(e),
        (Ok(()), Err(e)) => Err(format!("profile deletion failed: {e}")),
        (Err(e), Err(d)) => Err(format!("{e}; profile deletion failed: {d}")),
    }
}


fn emergency_scenarios(sandbox: &Sandbox, executable: &Path, workspace: &Path) -> Result<(), String> {
    use std::io::Write;
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    for scenario in ["cancel", "panic", "blocked-ipc", "deadline"] {
        let mut child = spawn::spawn(sandbox, executable.into(),
            vec!["--fixture-emergency-child".into()], true, Default::default(),
            Vec::new(), Some(workspace.to_path_buf()), Stdio::Piped,
            Stdio::Piped, Stdio::Piped).map_err(err)?;
        let started = Instant::now();
        let entered = Arc::new(AtomicBool::new(false));
        // The fixed child never reads stdin or writes stdout/stderr. These are
        // real inherited OS pipes inside the owned AppContainer Job.
        struct SaturatedInput<W> {
            inner: W,
            entered: Arc<AtomicBool>,
            saturate: bool,
        }
        impl<W: Write> Write for SaturatedInput<W> {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                if self.saturate {
                    self.entered.store(true, Ordering::Release);
                    self.inner.write_all(&[0u8; 65536])?;
                }
                self.inner.write(data)
            }
            fn flush(&mut self) -> std::io::Result<()> { self.inner.flush() }
        }
        let input = child.stdin.take().ok_or("missing emergency stdin")?;
        let text = child.stdout.take().ok_or("missing emergency stdout")?;
        let control = child.stderr.take().ok_or("missing emergency stderr")?;
        // Never allow scope cleanup to be skipped on an exchange error, panic,
        // or blocked OS write/read. The callback runs before scoped IO joins.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            drm_llm::pipe_transport::exchange_owned(
                SaturatedInput {
                    inner: input,
                    entered: Arc::clone(&entered),
                    saturate: scenario == "blocked-ipc",
                },
                control, text, "trusted", "fixed-prompt", 1, 8,
                started + Duration::from_secs(if scenario == "deadline" { 1 } else { 5 }),
                || match scenario {
                    "cancel" => started.elapsed() >= Duration::from_millis(150),
                    "blocked-ipc" => entered.load(Ordering::Acquire)
                        && started.elapsed() >= Duration::from_millis(250),
                    "panic" => panic!("intentional exchange cancellation callback panic"),
                    _ => false,
                },
                |completed| {
                    if completed { return Err("emergency exchange unexpectedly completed".into()); }
                    let killed = child.kill();
                    let exited = wait_scope(&mut child, Duration::from_secs(5));
                    if !matches!(exited, Ok(Some(_))) {
                        eprintln!("emergency {scenario} scope unresolved: {killed:?}; {exited:?}");
                        std::process::abort();
                    }
                    killed.map_err(err)?;
                    Ok(())
                },
            )
        }));
        // Callback already confirmed Job-wide exit before pipe thread join.
        if !matches!(wait_scope(&mut child, Duration::from_millis(250)), Ok(Some(_))) {
            return Err(format!("{scenario}: scope still active after exchange"));
        }
        if started.elapsed() >= Duration::from_secs(7) {
            return Err(format!("{scenario}: termination exceeded bound"));
        }
        match (scenario, result) {
            ("panic", Err(_)) => {}
            ("panic", _) => return Err("panic scenario did not panic".into()),
            ("cancel", Ok(Err(ref e))) if e == "exchange cancelled" => {}
            ("blocked-ipc", Ok(Err(ref e)))
                if e == "exchange cancelled" && entered.load(Ordering::Acquire) => {}
            ("deadline", Ok(Err(ref e)))
                if e == "pipe deadline exceeded" || e == "exchange cancelled or expired" => {}
            (_, Ok(Err(e))) => return Err(format!("{scenario}: unexpected error: {e}")),
            _ => return Err(format!("{scenario}: expected failure did not occur")),
        }
        println!("fixture.{scenario}=pass");
        println!("fixture.{scenario}.scope_exit=pass");
    }
    Ok(())
}

fn reference_inference(sandbox: &Sandbox, workspace: &Path, readonly: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let model = readonly.join("reference.gguf");
    let before = fs::read(&model).map_err(err)?;
    let worker = readonly.join("drm-llama-reference.exe");
    let mut child = spawn::spawn(sandbox, worker.into(), Vec::new(), true,
        Default::default(), Vec::new(), Some(workspace.to_path_buf()),
        Stdio::Piped, Stdio::Null, Stdio::Null).map_err(|e| format!("reference spawn: {e}"))?;
    println!("reference.pre_resume=pass");
    // A small fixed control message fits the pipe; dropping it closes the endpoint.
    let sent = child.stdin.take().ok_or("missing inherited control pipe")
        .and_then(|mut pipe| pipe.write_all(b"DRMREF1\n").map_err(|_| "reference request write failed"));
    let outcome = if sent.is_ok() { wait_scope(&mut child, Duration::from_secs(30)) }
        else { Err("reference request failed".into()) };
    let status = match outcome {
        Ok(Some(status)) => status,
        other => {
            let kill = child.kill();
            if !matches!(wait_scope(&mut child, Duration::from_secs(5)), Ok(Some(_))) {
                eprintln!("reference scope cleanup unresolved: {kill:?}");
                std::process::abort();
            }
            return Err(format!("reference scope failed: {other:?}"));
        }
    };
    println!("reference.scope_exit=pass");
    if !status.success() {
        return Err(format!("reference worker failed: {:?}", status.code()));
    }
    drop(child);
    if fs::read(&model).map_err(err)? != before {
        return Err("reference model changed".into());
    }
    let file = fs::File::open(workspace.join("reference-result.txt")).map_err(err)?;
    let mut bytes = Vec::new();
    file.take(8193).read_to_end(&mut bytes).map_err(err)?;
    if bytes.len() > 8192 { return Err("oversized reference result".into()); }
    let result = String::from_utf8(bytes).map_err(err)?;
    let parts: Vec<_> = result.splitn(8, '\n').collect();
    if parts.len() != 8 || parts[0] != "DRMREF1" || parts[7].trim().is_empty() {
        return Err("invalid reference result".into());
    }
    let values: Vec<u128> = parts[1..7].iter()
        .map(|s| s.parse::<u128>()).collect::<Result<_, _>>().map_err(err)?;
    if values[0] == 0 || !(1..=24).contains(&values[1]) ||
        values[3] > values[4] || values[4] > values[5] {
        return Err("invalid reference metrics".into());
    }
    println!("reference.prompt_tokens={}", values[0]);
    println!("reference.generated_tokens={}", values[1]);
    println!("reference.load_us={}", values[2]);
    println!("reference.prefill_us={}", values[3]);
    println!("reference.ttft_us={}", values[4]);
    println!("reference.elapsed_us={}", values[5]);
    println!("reference.text={:?}", parts[7]);
    println!("reference.result=pass");
    Ok(())
}

fn framed_inference(sandbox: &Sandbox, workspace: &Path, readonly: &Path, exe: &Path) -> Result<(), String> {
    use std::io::Write;
    fs::OpenOptions::new().write(true).create_new(true).open(workspace.join("drmf-input")).map_err(err)?;
    let mut child = spawn::spawn(sandbox, readonly.join("drm-llama-reference.exe").into(),
        vec!["--drmf".into()], true, Default::default(), Vec::new(), Some(workspace.to_path_buf()),
        Stdio::Piped, Stdio::Null, Stdio::Null).map_err(err)?;
    let result: Result<(), String> = (|| {
        child.stdin.take().ok_or("missing control pipe")?.write_all(b"DRMREF1\n").map_err(err)?;
        let driver = exe.parent().ok_or("missing stage")?.join("drm-llama-reference.exe");
        let status = std::process::Command::new(driver).arg("--drive-drmf").arg(workspace)
            .arg("Once upon a time, a little dog").status().map_err(err)?;
        if !status.success() { return Err("DRMF driver failed".into()); }
        match wait_scope(&mut child, Duration::from_secs(5))? {
            Some(status) if status.success() => Ok(()),
            _ => Err("DRMF worker failed".into()),
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        if !matches!(wait_scope(&mut child, Duration::from_secs(5)), Ok(Some(_))) {
            std::process::abort();
        }
    }
    result?;
    let output = workspace.join("drmf-result");
    let metadata = fs::symlink_metadata(&output).map_err(err)?;
    if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 || metadata.len() == 0 || metadata.len() > 65536 {
        return Err("invalid isolated DRMF result artifact".into());
    }
    let text = fs::read_to_string(&output).map_err(err)?;
    if text.trim().is_empty() { return Err("empty isolated DRMF result".into()); }
    println!("reference.drmf.result=pass");
    Ok(())
}
