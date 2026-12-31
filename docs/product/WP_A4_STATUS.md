# WP A4 status — Providers / Router / Failover (#513)

Дата: 2026-12-30 · Сессия: `vibe/wp-a4-providers-eafe10` · Реализация: `crates/drm-router` (wave 2, #522), transport-agnostic, без реальной сети и ключей.

## Чеклист #513 → evidence

| Пункт | Статус | Где |
|---|---|---|
| audit drmAIcu | ✅ | доки `crates/drm-router/src/lib.rs` (R-096 sse-v1, ADR-09/12/16, R-052/053, SEC-01/02) + `docs/product/MIGRATION_AUDIT_drmAIcu.md` (#553) |
| adapter contract | ✅ | `provider.rs`: `ProviderAdapter` trait, `ProviderProfile`, `ChatRequest`, `StreamEvent`, `CancelToken` |
| Ollama / LM Studio / Strata / Bionic | ✅ (stub-контракты) | `ProviderKind` + `ProviderProfile::ollama/lm_studio/strata/bionic` с дефолтными base_url и context_limit |
| cloud API (Groq/OpenRouter/Gemini/HF/Together/generic) | ✅ (контракт, opt-in only) | `CloudVendor`; cloud требует explicit consent (`allow_cloud=false` default) |
| credentials | ✅ | `credentials.rs`: `Secret` с redaction, `redact_text`; ключи только env/OS store, не в журналах (SEC-02) |
| streaming / cancel | ✅ | `StreamEvent::Delta/Done/Error`, cooperative `CancelToken` в `StubStream` |
| quota / tokens | ✅ | `quota.rs`: окна hour/day UTC, hard-stop, без silent fallback в paid |
| cost budget | ✅ | `Router::set_budget` (failover.rs) |
| model matrix | ✅ | `matrix.rs`: capability matrix + success-rate/latency stats, local-first scoring |
| failover / circuit breaker | ✅ | `failover.rs` chain local→cloud free→cloud paid, `circuit.rs` per-hop breaker, cooldown 60s, max_hops 3; триггер — только 429 (`error.rs::is_quota_trigger`) |
| routing journal | ✅ | `journal.rs`: redacted journal, counters only |

## Evidence

- `cargo test -p drm-router` — 9/9 suites PASS, 0 failed (контракты, credentials, failover, journal, matrix, providers, quota).
- Native inference и shared contracts — вне scope, как и договаривались.

## Блокеры / следующие шаги

- Реальные HTTP-адаптеры (Ollama/LM Studio/cloud) — следующий транш после owner-решения по transport (сейчас адаптеры — детерминированные stubs, сетевых вызовов нет).
- Интеграция с desktop IPC — отдельный пакет.
