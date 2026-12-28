//! One pinned engineering model, one prompt, one request. Never ship this fixture.
use super::{admission::NativeAdmission, Finish, NativeBackend, Placement, Profile};
use llama_cpp_2::model::LlamaModel;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    time::Instant,
};

pub fn run() -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.file_name().and_then(|n| n.to_str()) != Some("rw")
        || std::env::var_os("DRM_HOST_ONLY_CANARY").is_some()
    {
        return Err("invalid isolated fixture environment".into());
    }
    let root = cwd.parent().ok_or("missing fixture parent")?;
    let path = root.join("ro").join("reference.gguf");
    let info = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !info.is_file() || info.len() != 1_185_376 {
        return Err("unexpected fixture model size".into());
    }
    // The host checks independently pinned SHA-256 before staging the read-only
    // file. The child does not accept paths, settings, or prompts from stdin.
    let mut request = [0u8; 8];
    std::io::stdin().read_exact(&mut request).map_err(|e| e.to_string())?;
    if &request != b"DRMREF1\n" {
        return Err("invalid fixture request".into());
    }
    let engine = NativeBackend::initialize().map_err(|e| format!("{e:?}"))?;
    let profile = Profile {
        placement: Placement::Cpu,
        context: 256,
        batch: 64,
        threads: 2,
        output_tokens: 24,
    };
    let params = engine.model_params(profile).map_err(|e| format!("{e:?}"))?
        .with_use_mmap(false).with_use_mlock(false);
    let load_start = Instant::now();
    let model = LlamaModel::load_from_file(&engine.backend, &path, &params)
        .map_err(|e| format!("reference load failed: {e:?}"))?;
    let load = load_start.elapsed();
    // The existing reference remains fixed; the DRMF mode is a separate
    // CI-only exercise of the actual admitted decoder.
    if std::env::args().nth(1).as_deref() == Some("--drmf") {
        return framed_reference(&engine, &model, profile, &cwd);
    }
    let prompt = "Once upon a time";
    let cancel_gate = NativeAdmission::new(1).map_err(|e| format!("{e:?}"))?;
    cancel_gate.cancel(1).map_err(|e| format!("{e:?}"))?;
    // A canceled one-shot admission must reject dispatch before llama.cpp.
    if cancel_gate.admit(1).is_ok() {
        return Err("pre-start cancellation permitted dispatch".into());
    }
    let cancelled = engine.decode_candidate(&model, profile, prompt, cancel_gate.cancellation_flag())
        .map_err(|e| format!("cancel control: {e:?}"))?;
    if cancelled.reason != Finish::Cancelled || cancelled.generated_tokens != 0 {
        return Err("pre-start cancellation failed".into());
    }
    verify_cancellation_order(&engine, &model, profile, prompt)?;
    let generation_gate = NativeAdmission::new(2).map_err(|e| format!("{e:?}"))?;
    let result = engine.decode_admitted(&model, profile, prompt, 2, &generation_gate)
        .map_err(|e| format!("reference decode failed: {e:?}"))?;
    if generation_gate.admit(2).is_ok() {
        return Err("duplicate native dispatch permitted".into());
    }
    let ttft = result.first_token.ok_or("no generated token")?;
    if result.generated_tokens == 0 || result.generated_tokens > 24 ||
        result.text.trim().is_empty() || result.text.len() > 4096 ||
        result.reason == Finish::Cancelled {
        return Err("reference generated no valid text".into());
    }
    // Drop model/context before reporting success; backend teardown follows.
    drop(model);
    drop(engine);
    let mut out = OpenOptions::new().write(true).create_new(true)
        .open(cwd.join("reference-result.txt")).map_err(|e| e.to_string())?;
    write!(out, "DRMREF1\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        result.prompt_tokens, result.generated_tokens, load.as_micros(),
        result.prefill.as_micros(), ttft.as_micros(), result.elapsed.as_micros(), result.text)
        .map_err(|e| e.to_string())?;
    out.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}

fn verify_cancellation_order(
    engine: &NativeBackend,
    model: &LlamaModel,
    profile: Profile,
    prompt: &str,
) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};

    let prefill_cancelled = AtomicBool::new(false);
    let mut saw_prefill = false;
    let mut prefill_emitted = 0usize;
    let prefill = engine
        .decode_conversation(
            model,
            profile,
            prompt,
            &[],
            None,
            None,
            None,
            &prefill_cancelled,
            |_| {
                prefill_emitted += 1;
                Ok(())
            },
            |report| {
                if report.starts_with("stage=prefill\n") {
                    saw_prefill = true;
                    prefill_cancelled.store(true, Ordering::Release);
                }
                Ok(())
            },
        )
        .map_err(|error| format!("prefill cancellation decode: {error:?}"))?;
    if !saw_prefill
        || prefill.reason != Finish::Cancelled
        || prefill.generated_tokens != 0
        || prefill.first_token.is_some()
        || prefill_emitted != 0
    {
        return Err("cancel during prefill did not stop before decode".into());
    }

    let decode_cancelled = AtomicBool::new(false);
    let mut saw_first_token = false;
    let mut emitted = String::new();
    let decode = engine
        .decode_conversation(
            model,
            profile,
            prompt,
            &[],
            None,
            None,
            None,
            &decode_cancelled,
            |fragment| {
                emitted.push_str(fragment);
                Ok(())
            },
            |report| {
                if report.starts_with("stage=decoding\n")
                    && report.contains("generated_tokens=1\n")
                {
                    saw_first_token = true;
                    decode_cancelled.store(true, Ordering::Release);
                }
                Ok(())
            },
        )
        .map_err(|error| format!("decode cancellation decode: {error:?}"))?;
    if !saw_first_token
        || decode.reason != Finish::Cancelled
        || decode.generated_tokens != 1
        || decode.first_token.is_none()
        || decode.text != emitted
    {
        return Err("cancel during decode did not stop after the first token".into());
    }
    Ok(())
}

fn framed_reference(
    engine: &NativeBackend,
    model: &LlamaModel,
    profile: Profile,
    cwd: &std::path::Path,
) -> Result<(), String> {
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    use std::time::Duration;
    // CI-only appendable control file: no network capability or new
    // production transport. A bounded wait and close flag unblock the reader.
    struct Input {
        file: fs::File,
        closed: Arc<AtomicBool>,
        deadline: Instant,
    }
    impl Read for Input {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            loop {
                if self.closed.load(Ordering::Acquire) { return Ok(0); }
                let n = self.file.read(buf)?;
                if n != 0 || buf.is_empty() { return Ok(n); }
                if Instant::now() >= self.deadline {
                    return Err(std::io::ErrorKind::TimedOut.into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    let closed = Arc::new(AtomicBool::new(false));
    let reader = Input {
        file: fs::File::open(cwd.join("drmf-input")).map_err(|e| e.to_string())?,
        closed: closed.clone(),
        deadline: Instant::now() + Duration::from_secs(25),
    };
    let mut text = OpenOptions::new().write(true).create_new(true)
        .open(cwd.join("drmf-text")).map_err(|e| e.to_string())?;
    let mut control = OpenOptions::new().write(true).create_new(true)
        .open(cwd.join("drmf-control")).map_err(|e| e.to_string())?;
    super::serve_admitted_cpu(engine, model, profile, 1, reader, "reference-ci",
        move || closed.store(true, Ordering::Release), &mut text, &mut control)
        .map_err(|e| format!("framed reference: {e:?}"))
}

 // Host-side CI driver. It never loads a model or launches a worker.
pub fn drive_framed_reference(workspace: &std::path::Path, prompt: &str) -> Result<(), String> {
    use drm_llm::protocol::{read_frame, write_frame, Channel, Control, Frame, GenerationGate, TerminalState};
    use std::time::Duration;
    let err = |e| format!("{e:?}");
    let mut gate = GenerationGate::new("reference-ci".into(), prompt.into(), 1).map_err(err)?;
    let mut input = OpenOptions::new().append(true).open(workspace.join("drmf-input")).map_err(|e| e.to_string())?;
    write_frame(&mut input, Channel::Control, &Frame::Control(gate.hello())).map_err(err)?;
    input.flush().map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut control = loop {
        if let Ok(file) = fs::File::open(workspace.join("drmf-control")) {
            if file.metadata().map_err(|e| e.to_string())?.len() >= 28 {
                break file;
            }
        }
        if Instant::now() >= deadline { return Err("HelloAck timeout".into()); }
        std::thread::sleep(Duration::from_millis(10));
    };
    // Read only complete frames from the growing fixture files.
    fn next(file: &mut fs::File, channel: Channel, deadline: Instant) -> Result<Frame, String> {
        use std::io::{Seek, SeekFrom};
        loop {
            let start = file.stream_position().map_err(|e| e.to_string())?;
            match read_frame(file, channel) {
                Ok(Some(frame)) => return Ok(frame),
                Ok(None) | Err(drm_llm::protocol::ProtocolError::Truncated) => {
                    file.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
                }
                Err(e) => return Err(format!("{e:?}")),
            }
            if Instant::now() >= deadline { return Err("frame timeout".into()); }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let Frame::Control(ack) = next(&mut control, Channel::Control, deadline)? else { return Err("expected HelloAck".into()); };
    gate.accept_ack(&ack).map_err(err)?;
    let generate = gate.generate(prompt, 24).map_err(err)?;
    write_frame(&mut input, Channel::Control, &Frame::Control(generate)).map_err(err)?;
    input.flush().map_err(|e| e.to_string())?;
    let Frame::Control(Control::Terminal { generation_id: 1, through_sequence, state: TerminalState::Completed }) =
        next(&mut control, Channel::Control, deadline)? else { return Err("expected completed terminal".into()); };
    if !(1..=4096).contains(&through_sequence) { return Err("invalid terminal watermark".into()); }
    let mut text = fs::File::open(workspace.join("drmf-text")).map_err(|e| e.to_string())?;
    let mut output = String::new();
    for expected in 1..=through_sequence {
        match next(&mut text, Channel::Text, deadline)? {
            Frame::Text { generation_id: 1, sequence, text } if sequence == expected => output.push_str(&text),
            _ => return Err("invalid text sequence".into()),
        }
        if output.len() > 65536 { return Err("oversized output".into()); }
    }
    if output.trim().is_empty() { return Err("empty output".into()); }
    println!("reference.drmf.text={output:?}");
    // The host checks a concrete bounded artifact, not only a driver exit code.
    let mut result = OpenOptions::new().write(true).create_new(true)
        .open(workspace.join("drmf-result")).map_err(|e| e.to_string())?;
    result.write_all(output.as_bytes()).map_err(|e| e.to_string())?;
    result.sync_all().map_err(|e| e.to_string())?;
    Ok(())
}

/// CI-only pinned real GGUF decoding over production DRMF stdin/stdout/stderr.
/// The host independently verifies model/executable bytes and isolates the
/// worker. This is not a trusted release issuer or a user-model API.
#[cfg(windows)]
pub fn serve_real_stdio_reference<R: Read + Send>(
    reader: R,
    close_reader: impl FnOnce(),
    text: &mut impl Write,
    control: &mut impl Write,
) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.file_name().and_then(|n| n.to_str()) != Some("rw")
        || std::env::var_os("DRM_HOST_ONLY_CANARY").is_some()
    {
        return Err("invalid isolated worker environment".into());
    }
    let root = cwd.parent().ok_or("missing owned staging root")?;
    let path = root.join("ro").join("model.gguf");
    let info = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !info.is_file() || info.len() != 1_185_376 {
        return Err("reference model layout mismatch".into());
    }
    let mut engine =
        NativeBackend::initialize().map_err(|e| format!("native backend init: {e:?}"))?;
    // stderr is a DRMF Control channel, not a diagnostic stream.
    engine.backend.void_logs();
    let profile = Profile {
        placement: Placement::Cpu,
        context: 256,
        batch: 64,
        threads: 2,
        output_tokens: 24,
    };
    let params = engine.model_params(profile).map_err(|e| format!("model profile: {e:?}"))?
        .with_use_mmap(false).with_use_mlock(false);
    let model = LlamaModel::load_from_file(&engine.backend, &path, &params)
        .map_err(|e| format!("reference load: {e:?}"))?;
    super::serve_admitted_cpu(
        &engine, &model, profile, 1, reader, "drm-real-stdio-r1",
        close_reader, text, control,
    ).map_err(|e| format!("real DRMF stream: {e:?}"))
}
