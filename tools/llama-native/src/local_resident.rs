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
        let Request::Generate { id, prompt, history, response_mode, system_prompt, sampling } = request;
        if previous.checked_add(1) != Some(id) { return Err("non-monotonic local generation".into()); }
        previous = id;
        let mut sequence = 0u64;
        let stream = RefCell::new(&mut output);
        let mut latest = String::new();
        let cancelled = AtomicBool::new(false);
        // Stop is enforced by the owning host terminating/reaping this local
        // process. No protected transport or cancellation capability is claimed.
        let result = engine.decode_conversation(&model, profile, &prompt, &history, Some(response_mode),
            system_prompt.as_deref(), sampling, &cancelled,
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
        let (final_report, error) = terminal_outcome(result, &latest, profile, sequence);
        if let Some(report) = final_report {
            emit(&mut output, Event::Metrics { id, report })?;
        }
        // decode_conversation returned and dropped its per-turn context.
        // This terminal is behind every committed output frame on one pipe.
        emit(&mut output, Event::Terminal { id, through: sequence, error })?;
    }
    Ok(())
}

// Preserve measured decode outcome even when the worker emitted no text.
// A zero-delta terminal remains a failure for the host's TurnGate, but must
// not discard the genuine native finish reason and token accounting.
fn measured_prefill(generation: &Generation) -> Option<Duration> {
    if matches!(&generation.reason, Finish::Cancelled) && generation.prompt_tokens == 0 {
        None
    } else {
        Some(generation.prefill)
    }
}

fn terminal_outcome(
    result: Result<Generation, EngineError>,
    latest: &str,
    profile: Profile,
    sequence: u64,
) -> (Option<String>, Option<String>) {
    match result {
        Ok(generation) => {
            let prefill = measured_prefill(&generation);
            let decode = prefill
                .map(|prefill| generation.elapsed.saturating_sub(prefill));
            let seconds = decode.map_or(0.0, |value| value.as_secs_f64());
            let prefill_ms = prefill
                .map(|value| value.as_millis().to_string())
                .unwrap_or_default();
            let first_token_ms = generation
                .first_token
                .map(|value| value.as_millis().to_string())
                .unwrap_or_default();
            let decode_ms = decode
                .map(|value| value.as_millis().to_string())
                .unwrap_or_default();
            // Undefined throughput stays unknown; never invent a positive rate.
            let rate = if seconds > 0.0 && generation.generated_tokens > 0 {
                format!("{:.2}", generation.generated_tokens as f64 / seconds)
            } else {
                String::new()
            };
            let finish_reason = match generation.reason {
                Finish::EndOfGeneration => "end_of_generation",
                Finish::TokenLimit => "token_limit",
                Finish::Cancelled => "cancelled",
            };
            let report = format!(
                "{latest}\nelapsed_ms={}\nprefill_ms={prefill_ms}\nfirst_token_ms={first_token_ms}\ndecode_ms={decode_ms}\ngenerated_tokens={}\noutput_token_limit={}\nfinish_reason={finish_reason}\ntokens_per_second={rate}\n",
                generation.elapsed.as_millis(), generation.generated_tokens, profile.output_tokens,
            );
            let error = if sequence > 0 && !generation.text.is_empty() {
                None
            } else {
                Some("Model returned no text".into())
            };
            (Some(report), error)
        }
        Err(error) => (None, Some(format!("GGUF decode failed: {error:?}"))),
    }
}

#[cfg(test)]
mod terminal_outcome_tests {
    use super::*;

    fn profile() -> Profile {
        Profile { placement: Placement::Cpu, context: 2048, batch: 128,
            threads: 4, output_tokens: 128 }
    }

    fn generation(text: &str, tokens: u32, reason: Finish) -> Generation {
        Generation { text: text.into(), prompt_tokens: 17, generated_tokens: tokens,
            prefill: Duration::from_millis(12), first_token: None,
            elapsed: Duration::from_millis(32), reason }
    }

    #[test]
    fn immediate_eog_preserves_actual_zero_token_metrics_but_terminal_stays_failed() {
        let (report, error) = terminal_outcome(
            Ok(generation("", 0, Finish::EndOfGeneration)),
            "stage=prefill\nprompt_tokens=17", profile(), 0,
        );
        let report = report.expect("valid zero-output completion has native metrics");
        assert_eq!(error.as_deref(), Some("Model returned no text"));
        assert!(report.contains("prompt_tokens=17"));
        assert!(report.contains("generated_tokens=0"));
        assert!(report.contains("finish_reason=end_of_generation"));
        assert!(report.contains("prefill_ms=12"));
        assert!(report.contains("first_token_ms=\n"));
        assert!(report.contains("decode_ms=20"));
        assert!(report.contains("output_token_limit=128"));
        assert!(report.contains("tokens_per_second=\n"));
    }

    #[test]
    fn nonempty_answer_retains_success_and_measured_final_rate() {
        let mut generation = generation("hello", 3, Finish::TokenLimit);
        generation.first_token = Some(Duration::from_millis(20));
        let (report, error) = terminal_outcome(
            Ok(generation),
            "stage=decoding\nresponse_policy=model_default",
            profile(),
            1,
        );
        assert!(error.is_none());
        let report = report.unwrap();
        assert!(report.contains("finish_reason=token_limit"));
        assert!(report.contains("generated_tokens=3"));
        assert!(report.contains("prefill_ms=12"));
        assert!(report.contains("first_token_ms=20"));
        assert!(report.contains("tokens_per_second=150.00"));
    }

    #[test]
    fn no_text_with_nonzero_native_tokens_does_not_forge_answer() {
        let mut generation = generation("", 4, Finish::EndOfGeneration);
        generation.first_token = Some(Duration::from_millis(20));
        let (report, error) = terminal_outcome(Ok(generation), "", profile(), 0);
        assert_eq!(error.as_deref(), Some("Model returned no text"));
        let report = report.unwrap();
        assert!(report.contains("generated_tokens=4"));
        assert!(report.contains("prefill_ms=12"));
        assert!(report.contains("first_token_ms=20"));
        assert!(report.contains("decode_ms=20"));
    }

    #[test]
    fn measured_zero_prefill_is_not_treated_as_missing() {
        let mut generation = generation("", 0, Finish::Cancelled);
        generation.prefill = Duration::ZERO;
        generation.elapsed = Duration::from_millis(25);
        let (report, _) = terminal_outcome(Ok(generation), "", profile(), 0);
        let report = report.unwrap();
        assert!(report.contains("prefill_ms=0"));
        assert!(report.contains("decode_ms=25"));
    }

    fn assert_early_cancellation_has_unmeasured_timing(latest: &str) {
        let generation = Generation {
            text: String::new(),
            prompt_tokens: 0,
            generated_tokens: 0,
            prefill: Duration::ZERO,
            first_token: None,
            elapsed: Duration::from_millis(25),
            reason: Finish::Cancelled,
        };
        let (report, error) = terminal_outcome(Ok(generation), latest, profile(), 0);
        assert_eq!(error.as_deref(), Some("Model returned no text"));
        let report = report.expect("cancelled finish reason remains available");
        assert!(report.contains("elapsed_ms=25"));
        assert!(report.contains("prefill_ms=\n"));
        assert!(report.contains("first_token_ms=\n"));
        assert!(report.contains("decode_ms=\n"));
        assert!(!report.contains("prefill_ms=0"));
        assert!(!report.contains("decode_ms=25"));
        assert!(report.contains("finish_reason=cancelled"));
        assert!(report.contains("tokens_per_second=\n"));
    }

    #[test]
    fn cancellation_before_prefill_leaves_unmeasured_timing_unknown() {
        assert_early_cancellation_has_unmeasured_timing("");
    }

    #[test]
    fn cancellation_during_prefill_leaves_unmeasured_timing_unknown() {
        assert_early_cancellation_has_unmeasured_timing("stage=prefill\nprompt_tokens=17");
    }

    #[test]
    fn cancellation_during_decode_preserves_actual_timing() {
        let (report, error) = terminal_outcome(
            Ok(generation("", 0, Finish::Cancelled)),
            "stage=decoding\nprompt_tokens=17",
            profile(),
            0,
        );
        assert_eq!(error.as_deref(), Some("Model returned no text"));
        let report = report.unwrap();
        assert!(report.contains("prefill_ms=12"));
        assert!(report.contains("decode_ms=20"));
        assert!(report.contains("finish_reason=cancelled"));
        assert!(report.contains("tokens_per_second=\n"));
    }

    #[test]
    fn actual_decoder_failure_does_not_forge_final_measurements() {
        let (report, error) = terminal_outcome(
            Err(EngineError::Decode), "stage=prefill", profile(), 0,
        );
        assert!(report.is_none());
        assert_eq!(error.as_deref(), Some("GGUF decode failed: Decode"));
    }
}
