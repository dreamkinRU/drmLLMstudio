//! Owned local GGUF process cache. A successful turn retains the loaded model;
//! a cancelled, failed, malformed or timed out turn kills and reaps it.
use super::local_inference::{InferenceSettings, Stage};
#[cfg(windows)]
use super::local_inference::{fresh_id, open_local_model};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use drm_composition::LocalChat;
use drm_llm::local_wire::{self, Event, Request, ResponseMode, Turn, TurnGate};
use std::{
    fs::{self, File},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{atomic::{AtomicBool, Ordering}, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

// Preserve the existing five-minute startup and no-progress bound. Only
// a manually selected larger output budget extends the absolute turn bound.
const IDLE_TIMEOUT: Duration = Duration::from_secs(300);
fn turn_timeout(max_new_tokens: u32) -> Duration {
    Duration::from_secs(300 * u64::from(max_new_tokens.clamp(1, 4096).div_ceil(512)))
}

pub struct ResidentWorker {
    child: Child,
    input: Option<mpsc::SyncSender<Request>>,
    events: Option<mpsc::Receiver<Result<Event, String>>>,
    reader: Option<JoinHandle<()>>,
    writer: Option<JoinHandle<()>>,
    _model: File,
    _stage: Stage,
    next_id: u64,
    ready_report: String,
    turn_timeout: Duration,
}

impl ResidentWorker {
    #[cfg(windows)]
    pub fn spawn(model: &Path, worker: &Path, settings: InferenceSettings) -> Result<Self, String> {
        let model_guard = open_local_model(model)?;
        let path = std::env::temp_dir().join(fresh_id("drm-resident"));
        fs::create_dir(&path).map_err(|e| e.to_string())?;
        let stage = Stage(path);
        fs::create_dir(stage.0.join("rw")).map_err(|e| e.to_string())?;
        let load_log = File::create(stage.0.join("rw").join("placement.log")).map_err(|e| e.to_string())?;
        let child = Command::new(worker)
            // CREATE_NO_WINDOW: keep the console worker invisible without changing its pipes.
            .creation_flags(0x0800_0000)
            .current_dir(stage.0.join("rw")).env_clear()
            .env("DRM_LOCAL_RESIDENT", "1")
            .env("DRM_LOCAL_MODEL_PATH", model)
            .env("DRM_LOCAL_BACKEND", settings.backend.worker_value())
            .env("DRM_LOCAL_CONTEXT", settings.context.to_string())
            .env("DRM_LOCAL_OUTPUT_TOKENS", settings.max_new_tokens.to_string())
            .env("DRM_LOCAL_THREADS", settings.threads.to_string())
            .env("DRM_LOCAL_GPU_LAYERS", settings.gpu_layers.to_string())
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::from(load_log))
            .spawn().map_err(|e| format!("resident worker spawn: {e}"))?;
        let mut runtime = Self {
            child, input: None, events: None, reader: None, writer: None,
            _model: model_guard, _stage: stage, next_id: 1, ready_report: String::new(),
            turn_timeout: turn_timeout(settings.max_new_tokens),
        };
        let mut input = runtime.child.stdin.take().ok_or("resident stdin unavailable")?;
        let mut output = runtime.child.stdout.take().ok_or("resident stdout unavailable")?;
        let (tx, rx) = mpsc::sync_channel::<Request>(1);
        let (out_tx, events) = mpsc::sync_channel(64);
        runtime.input = Some(tx);
        runtime.events = Some(events);
        runtime.writer = Some(thread::Builder::new().name("drm-resident-write".into()).spawn(move || {
            while let Ok(request) = rx.recv() {
                if local_wire::send(&mut input, &request).is_err() { break; }
            }
        }).map_err(|e| format!("resident writer: {e}"))?);
        runtime.reader = Some(thread::Builder::new().name("drm-resident-read".into()).spawn(move || {
            loop {
                match local_wire::receive::<Event>(&mut output) {
                    Ok(Some(event)) => { if out_tx.send(Ok(event)).is_err() { break; } }
                    Ok(None) => break,
                    Err(error) => { let _ = out_tx.send(Err(error.to_string())); break; }
                }
            }
        }).map_err(|e| format!("resident reader: {e}"))?);
        Ok(runtime)
    }

    #[cfg(not(windows))]
    pub fn spawn(_: &Path, _: &Path, _: InferenceSettings) -> Result<Self, String> {
        Err("local resident worker requires Windows".into())
    }

    pub fn alive(&mut self) -> bool { matches!(self.child.try_wait(), Ok(None)) }

    fn next_event(&self, cancelled: &AtomicBool, deadline: Instant) -> Result<Event, String> {
        loop {
            if cancelled.load(Ordering::Acquire) { return Err("stage=cancelled: exchange cancelled".into()); }
            if Instant::now() >= deadline { return Err("stage=timeout: no terminal before runtime deadline".into()); }
            match self.events.as_ref().ok_or("resident channel closed")?.recv_timeout(Duration::from_millis(25)) {
                Ok(event) => return event,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err("resident exited without terminal".into()),
            }
        }
    }

    pub fn prepare(&mut self, cancelled: &AtomicBool, metrics: &mut impl FnMut(&str)) -> Result<(), String> {
        if !self.ready_report.is_empty() {
            metrics(&format!("{}\nstage=model_reused\nwarm_model=1", self.ready_report));
            return Ok(());
        }
        let deadline = Instant::now() + IDLE_TIMEOUT;
        loop {
            match self.next_event(cancelled, deadline)? {
                Event::Loading { report } if report.len() <= 4096 => metrics(&report),
                Event::Ready { version, report } if version == local_wire::VERSION && !report.is_empty() && report.len() <= 4096 => {
                    self.ready_report = format!("{report}{}", placement_log_metrics(&self._stage.0.join("rw").join("placement.log")));
                    metrics(&format!("{}\nwarm_model=0", self.ready_report));
                    return Ok(());
                }
                Event::Fatal { error } => return Err(format!("stage=model_load_failed: {error}")),
                _ => return Err("invalid resident startup frame".into()),
            }
        }
    }

    pub fn generate(
        &mut self, prompt: &str, history: Vec<Turn>, response_mode: ResponseMode,
        system_prompt: Option<&str>, sampling: Option<drm_llm::local_wire::SamplingParams>,
        cancelled: &AtomicBool,
        chat: &mut LocalChat,
        mut delta: impl FnMut(&str, &str) -> Result<(), String>,
        mut metrics: impl FnMut(&str),
    ) -> Result<(), String> {
        if cancelled.load(Ordering::Acquire) { return Err("stage=cancelled: exchange cancelled".into()); }
        let id = self.next_id;
        let request = Request::Generate {
            id,
            prompt: prompt.to_owned(),
            history,
            response_mode,
            system_prompt: system_prompt.map(str::to_owned),
            sampling,
        };
        if !request.valid() { return Err("invalid context request".into()); }
        self.input.as_ref().ok_or("resident input unavailable")?.try_send(request)
            .map_err(|_| "resident request channel unavailable")?;
        let mut gate = TurnGate::new(id).map_err(|e| e.to_string())?;
        let absolute_deadline = Instant::now() + self.turn_timeout;
        let mut idle_deadline = Instant::now() + IDLE_TIMEOUT;
        loop {
            match self.next_event(cancelled, absolute_deadline.min(idle_deadline))? {
                Event::Delta { id: owner, seq: next, text } => {
                    gate.delta(owner, next, &text).map_err(|e| e.to_string())?;
                    let snapshot = chat.append(&text).map_err(|e| format!("durable delta: {e:?}"))?;
                    delta(&text, &snapshot.persisted_through_seq.to_string())?;
                    idle_deadline = Instant::now() + IDLE_TIMEOUT;
                }
                Event::Metrics { id: owner, report } if owner == id && report.len() <= 4096 => metrics(&report),
                Event::Terminal { id: owner, through, error } => {
                    if cancelled.load(Ordering::Acquire) { return Err("stage=cancelled: exchange cancelled".into()); }
                    if owner == id && through == 0 {
                        if let Some(ref error) = error { return Err(format!("stage=decode_failed: {error}")); }
                    }
                    gate.terminal(owner, through).map_err(|e| e.to_string())?;
                    if let Some(ref error) = error { return Err(format!("stage=decode_failed: {error}")); }
                    self.next_id = id.checked_add(1).ok_or("resident identity exhausted")?;
                    return Ok(());
                }
                Event::Fatal { error } => return Err(format!("resident failure: {error}")),
                _ => return Err("resident frame identity/order/watermark mismatch".into()),
            }
        }
    }
}

/// llama.cpp's own loading summary, not a count inferred from requested
/// layers. Read only the final attempt and never expose arbitrary log text.
fn placement_log_metrics(path: &Path) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let read = (|| -> std::io::Result<String> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        file.seek(SeekFrom::Start(len.saturating_sub(256 * 1024)))?;
        let mut bytes = Vec::new();
        file.take(256 * 1024).read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })();
    let log = read.unwrap_or_default();
    let layers = parse_placement_log(&log)
        .map_or_else(|| "\ngpu_layers_reported=\ngpu_layers_reported_total=\n".into(),
            |(n, total)| format!("\ngpu_layers_reported={n}\ngpu_layers_reported_total={total}\n"));
    let (gpu, host) = parse_model_buffers(&log);
    let fmt = |value: Option<f64>| value.map(|mib| format!("{mib:.2}")).unwrap_or_default();
    format!("{layers}gpu_model_buffer_mib={}\nhost_model_buffer_mib={}\n", fmt(gpu), fmt(host))
}

fn parse_placement_log(log: &str) -> Option<(u32, u32)> {
    let (_, attempt) = log.rsplit_once("drm_resident_load_attempt=")?;
    attempt.lines().rev().find_map(|line| {
        let (_, tail) = line.split_once("offloaded ")?;
        let (ratio, suffix) = tail.split_once(" layers to GPU")?;
        if !suffix.trim().is_empty() { return None; }
        let (n, total) = ratio.split_once('/')?;
        let (n, total) = (n.parse::<u32>().ok()?, total.parse::<u32>().ok()?);
        (total > 0 && n <= total).then_some((n, total))
    })
}

/// Report allocated model buffers from the loader, separately from
/// device-wide VRAM and from transient KV/compute buffers.
fn parse_model_buffers(log: &str) -> (Option<f64>, Option<f64>) {
    let Some((_, attempt)) = log.rsplit_once("drm_resident_load_attempt=") else { return (None, None); };
    let (mut gpu, mut host) = (None, None);
    for line in attempt.lines() {
        let Some((_, details)) = line.split_once("load_tensors:") else { continue; };
        let Some((name, size)) = details.split_once("model buffer size") else { continue; };
        let name = name.trim();
        let Some(size) = size.trim().strip_prefix('=') else { continue; };
        let Some(mib) = size.trim().strip_suffix("MiB").and_then(|v| v.trim().parse::<f64>().ok()) else { continue; };
        if !mib.is_finite() || !(0.0..=1_048_576.0).contains(&mib) { continue; }
        let target = if name.strip_prefix("Vulkan").is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())) {
            &mut gpu
        } else if name.starts_with("CPU") || name == "Vulkan_Host" {
            &mut host
        } else { continue; };
        *target = Some(target.unwrap_or(0.0) + mib);
    }
    (gpu, host)
}

impl Drop for ResidentWorker {
    fn drop(&mut self) {
        // Disconnect queues before joining (the read thread can be blocked on
        // a full bounded queue). Reap the process before releasing file handles.
        self.input.take();
        self.events.take();
        let _ = self.child.kill();
        if self.child.wait().is_err() { std::process::abort(); }
        if let Some(reader) = self.reader.take() { let _ = reader.join(); }
        if let Some(writer) = self.writer.take() { let _ = writer.join(); }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_only_the_last_native_load_attempt() {
        assert_eq!(parse_placement_log("load_tensors: offloaded 65/65 layers to GPU"), None);
        assert_eq!(parse_placement_log("drm_resident_load_attempt=1\nload_tensors: offloaded 65/65 layers to GPU\ndrm_resident_load_attempt=2\nload_tensors: offloaded 48/65 layers to GPU"), Some((48, 65)));
        assert_eq!(parse_placement_log("drm_resident_load_attempt=1\nload_tensors: offloaded 65/65 layers to GPU\ndrm_resident_load_attempt=2\nno summary"), None);
        assert_eq!(parse_placement_log("drm_resident_load_attempt=1\nload_tensors: offloaded 66/65 layers to GPU"), None);
    }
    #[test]
    fn model_buffer_report_excludes_previous_attempt_and_compute_buffers() {
        let log = "drm_resident_load_attempt=1\nload_tensors: Vulkan0 model buffer size = 9000.00 MiB\ndrm_resident_load_attempt=2\nload_tensors: Vulkan0 model buffer size = 4000.50 MiB\nload_tensors: CPU_Mapped model buffer size = 1500.00 MiB\nload_tensors: Vulkan_Host model buffer size = 12.50 MiB\nload_tensors: Vulkan0 compute buffer size = 200.00 MiB";
        assert_eq!(parse_model_buffers(log), (Some(4000.50), Some(1512.50)));
        assert_eq!(parse_model_buffers("no loader output"), (None, None));
    }
    #[test]
    fn local_output_budget_extends_only_bounded_turn_timeout() {
        assert_eq!(turn_timeout(128), IDLE_TIMEOUT);
        assert_eq!(turn_timeout(512), IDLE_TIMEOUT);
        assert_eq!(turn_timeout(1024), Duration::from_secs(600));
        assert_eq!(turn_timeout(2048), Duration::from_secs(1200));
        assert_eq!(turn_timeout(4096), Duration::from_secs(2400));
        assert_eq!(turn_timeout(u32::MAX), Duration::from_secs(2400));
    }
}
