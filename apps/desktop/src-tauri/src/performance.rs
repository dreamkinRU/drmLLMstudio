use drm_contracts::dto::PerformanceSnapshot;
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

fn text(value: &str, limit: usize) -> Option<String> {
    (!value.is_empty() && value.len() <= limit && !value.chars().any(char::is_control))
        .then(|| value.to_owned())
}

pub(crate) fn merge_report(
    previous: &PerformanceSnapshot,
    generation_id: &str,
    session_id: &str,
    report: &str,
) -> PerformanceSnapshot {
    if report.len() > 4096 {
        return previous.clone();
    }
    let fields: BTreeMap<&str, &str> = report
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let generation_changed = previous.generation_id.as_deref() != Some(generation_id)
        || previous.session_id.as_deref() != Some(session_id);
    let backend_changed = fields
        .get("backend")
        .and_then(|value| text(value, 32))
        .is_some_and(|backend| {
            previous
                .backend
                .as_ref()
                .is_some_and(|previous| previous != &backend)
        });
    let mut next = if generation_changed || backend_changed {
        PerformanceSnapshot::default()
    } else {
        previous.clone()
    };
    next.generation_id = Some(generation_id.to_owned());
    next.session_id = Some(session_id.to_owned());
    for (key, value) in fields {
        match key {
            "stage" => {
                if let Some(value) = text(value, 64) {
                    next.stage = Some(value);
                }
            }
            "backend" => {
                if let Some(value) = text(value, 32) {
                    next.backend = Some(value);
                }
            }
            "device" => {
                if let Some(value) = text(value, 128) {
                    next.device = Some(value);
                }
            }
            "model_load_ms" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.model_load_ms = Some(value);
                }
            }
            "first_token_ms" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.first_token_ms = Some(value);
                }
            }
            "prefill_ms" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.prefill_ms = Some(value);
                }
            }
            "decode_ms" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.decode_ms = Some(value);
                }
            }
            "elapsed_ms" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.elapsed_ms = Some(value);
                }
            }
            "generated_tokens" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.generated_tokens = Some(value);
                }
            }
            "tokens_per_second" => {
                if let Ok(value) = value.parse::<f64>() {
                    if value.is_finite() && value >= 0.0 {
                        next.decode_tokens_per_second = Some(value);
                    }
                }
            }
            "gpu_total_bytes" => {
                if let Ok(value) = value.parse::<u64>() {
                    next.gpu_total_bytes = Some(value.to_string());
                }
            }
            "gpu_free_bytes" => {
                if let Ok(value) = value.parse::<u64>() {
                    next.gpu_free_bytes = Some(value.to_string());
                }
            }
            "gpu_layers_requested" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.gpu_layers = Some(value);
                }
            }
            "gpu_model_buffer_mib" => {
                if let Ok(value) = value.parse::<f64>() {
                    if value.is_finite() && value >= 0.0 {
                        next.gpu_model_buffer_mib = Some(value);
                    }
                }
            }
            "host_model_buffer_mib" => {
                if let Ok(value) = value.parse::<f64>() {
                    if value.is_finite() && value >= 0.0 {
                        next.host_model_buffer_mib = Some(value);
                    }
                }
            }
            "prompt_tokens" => {
                if let Ok(value) = value.parse::<u32>() {
                    next.prompt_tokens = Some(value);
                }
            }
            _ => {}
        }
    }
    next.sampled_at_unix_ms = Some(
        u64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis(),
        )
        .unwrap_or(u64::MAX),
    );
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> PerformanceSnapshot {
        PerformanceSnapshot {
            generation_id: Some("gen-old".into()),
            session_id: Some("session".into()),
            stage: Some("decoding".into()),
            backend: Some("vulkan".into()),
            device: Some("GPU0".into()),
            model_load_ms: Some(10),
            first_token_ms: Some(100),
            prefill_ms: Some(80),
            decode_ms: Some(900),
            elapsed_ms: Some(1_000),
            generated_tokens: Some(10),
            decode_tokens_per_second: Some(11.11),
            gpu_total_bytes: Some("1000".into()),
            gpu_free_bytes: Some("250".into()),
            ram_total_bytes: Some("2000".into()),
            ram_available_bytes: Some("1000".into()),
            model_sha256: Some("a".repeat(64)),
            context_length: Some(2048),
            gpu_layers: Some(24),
            gpu_model_buffer_mib: Some(1024.0),
            host_model_buffer_mib: Some(512.0),
            prompt_tokens: Some(32),
            sampled_at_unix_ms: Some(1_000),
        }
    }

    #[test]
    fn real_worker_fields_merge_without_fabricating_missing_values() {
        let next = merge_report(
            &snapshot(),
            "gen-old",
            "session",
            "stage=decoding\nmodel_load_ms=12\nfirst_token_ms=125\nprefill_ms=85\ndecode_ms=1000\nelapsed_ms=1100\ngenerated_tokens=12\ntokens_per_second=12.5\ngpu_free_bytes=200\nunknown=ignored\nbroken",
        );
        assert_eq!(next.model_load_ms, Some(12));
        assert_eq!(next.first_token_ms, Some(125));
        assert_eq!(next.prefill_ms, Some(85));
        assert_eq!(next.decode_ms, Some(1000));
        assert_eq!(next.elapsed_ms, Some(1100));
        assert_eq!(next.generated_tokens, Some(12));
        assert_eq!(next.decode_tokens_per_second, Some(12.5));
        assert_eq!(next.gpu_total_bytes.as_deref(), Some("1000"));
        assert_eq!(next.gpu_free_bytes.as_deref(), Some("200"));
        assert_eq!(next.ram_total_bytes.as_deref(), Some("2000"));
    }

    #[test]
    fn empty_and_invalid_values_preserve_last_known_good() {
        let next = merge_report(
            &snapshot(),
            "gen-old",
            "session",
            "device=\nmodel_load_ms=NaN\nfirst_token_ms=NaN\ndecode_ms=-1\nelapsed_ms=-1\ngenerated_tokens=4294967296\ntokens_per_second=inf\ngpu_total_bytes=1.5\ngpu_free_bytes=",
        );
        let mut expected = snapshot();
        expected.sampled_at_unix_ms = next.sampled_at_unix_ms;
        assert_eq!(next, expected);
    }

    #[test]
    fn new_generation_or_backend_drops_stale_device_samples() {
        let next_generation = merge_report(
            &snapshot(),
            "gen-new",
            "session",
            "stage=prefill\nbackend=vulkan\ndevice=GPU1",
        );
        assert_eq!(next_generation.model_load_ms, None);
        assert_eq!(next_generation.first_token_ms, None);
        assert_eq!(next_generation.elapsed_ms, None);
        assert_eq!(next_generation.gpu_free_bytes, None);
        assert_eq!(next_generation.ram_total_bytes, None);
        assert_eq!(next_generation.device.as_deref(), Some("GPU1"));

        let next_backend = merge_report(
            &snapshot(),
            "gen-old",
            "session",
            "stage=model_loading\nbackend=cpu\ndevice=\ngpu_total_bytes=0\ngpu_free_bytes=0",
        );
        assert_eq!(next_backend.backend.as_deref(), Some("cpu"));
        assert_eq!(next_backend.device, None);
        assert_eq!(next_backend.first_token_ms, None);
        assert_eq!(next_backend.gpu_total_bytes.as_deref(), Some("0"));
    }

    #[test]
    fn calibration_fields_come_only_from_valid_worker_reports() {
        let next = merge_report(
            &snapshot(),
            "gen-old",
            "session",
            "gpu_layers_requested=32\ngpu_model_buffer_mib=1536.5\nhost_model_buffer_mib=256.25\nprompt_tokens=128",
        );
        assert_eq!(next.gpu_layers, Some(32));
        assert_eq!(next.gpu_model_buffer_mib, Some(1536.5));
        assert_eq!(next.host_model_buffer_mib, Some(256.25));
        assert_eq!(next.prompt_tokens, Some(128));
        assert!(next.sampled_at_unix_ms.is_some());

        let invalid = merge_report(
            &snapshot(),
            "gen-old",
            "session",
            "gpu_layers_requested=-1\ngpu_model_buffer_mib=NaN\nhost_model_buffer_mib=-2\nprompt_tokens=4294967296",
        );
        assert_eq!(invalid.gpu_layers, snapshot().gpu_layers);
        assert_eq!(
            invalid.gpu_model_buffer_mib,
            snapshot().gpu_model_buffer_mib
        );
        assert_eq!(
            invalid.host_model_buffer_mib,
            snapshot().host_model_buffer_mib
        );
        assert_eq!(invalid.prompt_tokens, snapshot().prompt_tokens);
    }

    #[test]
    fn durations_are_bounded_but_vram_uses_u64() {
        let next = merge_report(
            &snapshot(),
            "gen-old",
            "session",
            "first_token_ms=4294967296\ngpu_total_bytes=17179869184\ngpu_free_bytes=250",
        );
        assert_eq!(next.first_token_ms, Some(100));
        assert_eq!(next.gpu_total_bytes.as_deref(), Some("17179869184"));
        assert_eq!(next.gpu_free_bytes.as_deref(), Some("250"));
    }

    #[test]
    fn oversized_report_is_ignored() {
        let previous = snapshot();
        let report = format!("stage={}", "x".repeat(4096));
        assert_eq!(
            merge_report(&previous, "gen-old", "session", &report),
            previous
        );
    }
}
