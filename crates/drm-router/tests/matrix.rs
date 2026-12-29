//! Model matrix: local-first lookup, capability/context/VRAM/quota filters,
//! success-rate stats.

use drm_router::matrix::{Matrix, ModelEntry, TaskKind, TaskSpec};
use drm_router::provider::Tier;

fn matrix() -> Matrix {
    Matrix::new(vec![
        ModelEntry::local("llama-local", "ollama", 8192, 6.0),
        ModelEntry::local("qwen-local", "lmstudio", 32768, 8.0).with_tools(),
        ModelEntry::cloud("gpt-cloud", "openrouter", 200_000)
            .with_tools()
            .with_vision(),
        ModelEntry::cloud("fast-cloud", "groq", 128_000),
    ])
}

#[test]
fn local_first_wins_when_eligible() {
    let m = matrix();
    let d = m
        .lookup(&TaskSpec::chat(1000), false, &|_| true, Some(16.0))
        .unwrap();
    assert_eq!(d.provider, "ollama");
    assert_eq!(d.reason, "local-first");
}

#[test]
fn cloud_only_when_opted_in_and_no_local_candidate() {
    let m = matrix();
    // vision required: no local model has vision
    let task = TaskSpec {
        kind: TaskKind::Vision,
        context_tokens: 1000,
        requires_vision: true,
        requires_tools: false,
    };
    assert!(m.lookup(&task, false, &|_| true, Some(16.0)).is_none());
    let d = m.lookup(&task, true, &|_| true, Some(16.0)).unwrap();
    assert_eq!(d.provider, "openrouter");
    assert_eq!(d.reason, "cloud-opt-in");
}

#[test]
fn context_length_filters_candidates() {
    let m = matrix();
    // 100k context: only cloud models fit
    let d = m
        .lookup(&TaskSpec::chat(100_000), true, &|_| true, Some(16.0))
        .unwrap();
    assert_eq!(d.model, "gpt-cloud");
    // nothing fits beyond all limits
    assert!(m
        .lookup(&TaskSpec::chat(1_000_000), true, &|_| true, None)
        .is_none());
}

#[test]
fn vram_limit_excludes_local_models() {
    let m = matrix();
    // only 4 GiB available: both local models need more
    let d = m
        .lookup(&TaskSpec::chat(100), true, &|_| true, Some(4.0))
        .unwrap();
    assert_eq!(d.tier_of_provider(&m), Tier::Cloud);
}

trait TierOf {
    fn tier_of_provider(&self, m: &Matrix) -> Tier;
}
impl TierOf for drm_router::matrix::Decision {
    fn tier_of_provider(&self, m: &Matrix) -> Tier {
        m.models
            .iter()
            .find(|e| e.provider == self.provider && e.model == self.model)
            .map(|e| e.tier)
            .unwrap()
    }
}

#[test]
fn quota_filter_excludes_exhausted_provider() {
    let m = matrix();
    let d = m
        .lookup(&TaskSpec::chat(100), false, &|p| p != "ollama", Some(16.0))
        .unwrap();
    assert_eq!(d.provider, "lmstudio");
}

#[test]
fn record_result_updates_success_rate_and_latency() {
    let mut m = matrix();
    m.record_result("ollama", "llama-local", true, 100, 50);
    m.record_result("ollama", "llama-local", false, 300, 10);
    let stats = m.stats("ollama", "llama-local");
    assert_eq!(stats.attempts, 2);
    assert_eq!(stats.successes, 1);
    assert!((stats.success_rate() - 0.5).abs() < 1e-9);
    assert!((stats.avg_latency_ms() - 200.0).abs() < 1e-9);
    assert_eq!(stats.total_tokens, 60);
    // default stats for unknown model: success_rate 1.0
    assert_eq!(m.stats("x", "y").success_rate(), 1.0);
}

#[test]
fn success_rate_breaks_ties_between_locals() {
    let mut m = matrix();
    m.record_result("lmstudio", "qwen-local", true, 50, 10);
    m.record_result("lmstudio", "qwen-local", true, 50, 10);
    let d = m
        .lookup(&TaskSpec::chat(100), false, &|_| true, Some(16.0))
        .unwrap();
    assert_eq!(d.provider, "lmstudio", "higher success-rate local wins");
}
