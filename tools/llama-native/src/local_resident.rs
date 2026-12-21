//! Separate local worker entry point. The protected staged worker and DRMF
//! one-shot admission are deliberately unchanged.
use super::*;
use drm_llm::local_wire::{self, Event, Request};
use std::cell::RefCell;
use std::io::{Read, Write};

fn emit(out: &mut impl Write, event: Event) -> Result<(), String> {
    local_wire::send(out, &event).map_err(|e| format!("resident output: {e}"))
}

pub fn serve(mut input: impl Read, mut output: impl Write) -> Result<(), String> {
    let path = std::env::var_os("DRM_LOCAL_MODEL_PATH")
        .map(std::path::PathBuf::from).ok_or("missing selected model")?;
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    if cwd.file_name().and_then(|v| v.to_str()) != Some("rw")
        || std::env::var_os("DRM_HOST_ONLY_CANARY").is_some()
        || !path.is_absolute()
        || !path.file_name().and_then(|v| v.to_str()).is_some_and(local_wire::is_resident_model_file_name)
    {
        return Err("invalid resident worker layout".into());
    }
    let metadata = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !metadata.file_type().is_file() || !(64..=32 * 1024 * 1024 * 1024u64).contains(&metadata.len()) {
        return Err("invalid selected model".into());
    }
    emit(&mut output, Event::Loading { report: "stage=backend_initialization".into() })?;
    let mut engine = NativeBackend::initialize().map_err(|e| format!("backend: {e:?}"))?;
    // Keep native loader stderr until Ready for measured placement diagnostics.
    let mut profile = local_worker_profile(&engine)?;
    let automatic = matches!(std::env::var("DRM_LOCAL_BACKEND").as_deref(), Ok("auto"));
    let start = Instant::now();
    // Try the requested placement, then bounded reductions for Auto only.
    // These are attempted placements, not assumed offloaded layer counts.
    let original_placement = profile.placement;
    let mut attempts = vec![profile.placement];
    if automatic {
        if let Placement::Vulkan { device_index, layers } = profile.placement {
            for fallback in [32u32, 8] {
                if fallback < layers { attempts.push(Placement::Vulkan { device_index, layers: fallback }); }
            }
            attempts.push(Placement::Cpu);
        }
    }
    let mut loaded = None;
    for (index, placement) in attempts.into_iter().enumerate() {
        eprintln!("drm_resident_load_attempt={}", index + 1);
        profile.placement = placement;
        emit(&mut output, Event::Loading {
            report: format!("stage=model_loading\nload_attempt={}\n{}", index+1, placement_metrics(profile)),
        })?;
        let params = match engine.model_params(profile) {
            Ok(params) => params.with_use_mmap(false).with_use_mlock(false),
            Err(error) if automatic => {
                emit(&mut output, Event::Loading { report: format!("stage=placement_failed\nerror={error:?}\n{}", placement_metrics(profile)) })?;
                continue;
            }
            Err(error) => return Err(format!("profile: {error:?}")),
        };
        match LlamaModel::load_from_file(&engine.backend, &path, &params) {
            Ok(model) => { loaded = Some((model, index+1)); break; }
            Err(_) => {
                emit(&mut output, Event::Loading {
                    report: format!("stage=model_load_failed\nload_attempt={}\n{}", index+1, placement_metrics(profile)),
                })?;
            }
        }
    }
    let (model, load_attempt) = loaded.ok_or("GGUF model load failed; check model compatibility, RAM and VRAM")?;
    engine.backend.void_logs();
    let initial_gpu_layers = match original_placement {
        Placement::Cpu => 0,
        Placement::Vulkan { layers, .. } => layers,
    };
    emit(&mut output, Event::Ready {
        version: local_wire::VERSION,
        report: format!("stage=model_loaded\nload_attempt={load_attempt}\ngpu_layers_initial_requested={initial_gpu_layers}\nmodel_load_ms={}\nmodel_layers={}\n{}", start.elapsed().as_millis(), model.n_layer(), placement_metrics(profile)),
    })?;
    let mut previous = 0u64;
    while let Some(request) = local_wire::receive::<Request>(&mut input).map_err(|e| e.to_string())? {
        if !request.valid() { return Err("invalid local generation request".into()); }
        let Request::Generate { id, prompt, history, response_mode } = request;
        if previous.checked_add(1) != Some(id) { return Err("non-monotonic local generation".into()); }
        previous = id;
        let mut sequence = 0u64;
        let stream = RefCell::new(&mut output);
        let mut latest = String::new();
        let cancelled = AtomicBool::new(false);
        // Stop is enforced by the owning host terminating/reaping this local
        // process. No protected transport or cancellation capability is claimed.
        let result = engine.decode_conversation(&model, profile, &prompt, &history, Some(response_mode), &cancelled,
            |fragment| {
                let next = sequence.checked_add(1).ok_or(EngineError::OutputLimit)?;
                emit(&mut **stream.borrow_mut(), Event::Delta { id, seq: next, text: fragment.to_owned() })
                    .map_err(|_| EngineError::Decode)?;
                sequence = next;
                Ok(())
            },
            |report| {
                latest = report.to_owned();
                emit(&mut **stream.borrow_mut(), Event::Metrics { id, report: latest.clone() })
                    .map_err(|_| EngineError::Decode)
            });
        drop(stream);
        let error = match result {
            Ok(generation) if sequence > 0 && !generation.text.is_empty() => {
                // Recompute the final rate over the measured decoding interval,
                // not the last periodic sample and not model-load/prefill time.
                let decode = generation.elapsed.saturating_sub(generation.prefill);
                let seconds = decode.as_secs_f64();
                let rate = if seconds > 0.0 {
                    format!("{:.2}", generation.generated_tokens as f64 / seconds)
                } else {
                    String::new()
                };
                let finish_reason = match generation.reason {
                    Finish::EndOfGeneration => "end_of_generation",
                    Finish::TokenLimit => "token_limit",
                    Finish::Cancelled => "cancelled",
                };
                emit(&mut output, Event::Metrics {
                    id, report: format!("{latest}\nelapsed_ms={}\ndecode_ms={}\ngenerated_tokens={}\noutput_token_limit={}\nfinish_reason={finish_reason}\ntokens_per_second={rate}\n", generation.elapsed.as_millis(), decode.as_millis(), generation.generated_tokens, profile.output_tokens),
                })?;
                None
            }
            Ok(_) => Some("Model returned no text".into()),
            Err(e) => Some(format!("GGUF decode failed: {e:?}")),
        };
        // decode_conversation returned and dropped its per-turn context.
        // This terminal is behind every committed output frame on one pipe.
        emit(&mut output, Event::Terminal { id, through: sequence, error })?;
    }
    Ok(())
}
