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
