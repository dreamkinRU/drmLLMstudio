# Migration / Engineering Audit — drmAIcu → drmLLMstudio (WP A8, #512)

Дата: 2026-12-30 · Ветка: `vibe/wp-a8-migration-audit-eafe10` · Scope: docs/product only; TASKS/roadmap.json изменения — только proposal ниже, прямых правок нет.

## 1. Inventory drmAIcu (`dreamkinRU/drmAIcu`, v4.1.16 Vision, 03.12.2026)

Python + NiceGUI/Vite монолит: `main.py`, `api/` (30 route-файлов), `core/` (16 доменов), `src/` (React-страницы), `studio/`, `plugins/`, `patch_engine.py` + `patch_manifest.json` (crash-recoverable патчи), `rollback.html`, `launcher*.bat`.

| Домен drmAIcu | Файлов | Суть |
|---|---|---|
| core/providers, core/router, core/models | 14 | Ollama/Strata/LM Studio/Bionic/llama.cpp, router `sse-v1`, policy.json |
| core/mcp, core/plugins, core/skills, core/agents | 39 | MCP-интеграции, плагины, скиллы, vibe-pipeline |
| core/voice | 15 | ASR faster-whisper + TTS Piper, RU-only |
| core/screen, core/sandbox | 17 | Screen guardrails, UIA, sandbox |
| core/rag, core/memory, core/quota, core/audit | 12 | RAG, память, квоты, аудит permissions |
| core/updater, core/vibe | 12 | Rollback/updater, автономия |
| api/* | 30 | REST/SSE роуты (NiceGUI) |

Source IDs: 199 уникальных `R-xxx`/`ADR-xx` в docs+README; канонический план — `docs/ROADMAP_CONSOLIDATED.md`.

## 2. Studio inventory (drmLLMstudio @ v0.1.47)

Tauri v2 + Rust workspace: `apps/desktop` (React UI: chat, components/*, adapters/*, StudioApp) + 13 crates `crates/drm-*` (~16k строк Rust): composition, contracts, policy, storage, resources, llm, router, runtime, memory, obs, capability, ecosystem, platform. Frontend-движок темы/раскладки: `packages/visual`.

## 3. Licenses

- drmAIcu: **MIT** (Copyright 2026 DreamkinRU).
- drmLLMstudio: **Apache-2.0**.
- Вывод: код drmAIcu (MIT) совместим с Apache-2.0 при сохранении copyright-notice; **reuse допустим с атрибуцией**. Документы — без ограничений.

## 4. REUSE / ADAPT / NEW

| drmAIcu модуль | Статус | Куда в Studio |
|---|---|---|
| Router policy + `sse-v1` envelope, failover | **ADAPT** | `crates/drm-router` (уже wave 2, #522) — портировать policy schema и kinds judge/fast |
| Providers (Ollama/LM Studio/Strata/Bionic + llama.cpp local-only SSRF-guard) | **ADAPT** | `crates/drm-llm` + `drm-runtime`; cloud-провайдеры — только opt-in, см. WP A4 (#513, BLOCKED) |
| Local Model Manager (GGUF download, sha256, bench, VRAM advisor) | **REUSE(концепция)** | `apps/desktop/src-tauri/src/download.rs` + `models.rs` уже делают https+sha256+size-cap; bench/VRAM-advisor — NEW в drm-llm |
| Memory / RAG | **ADAPT** | `crates/drm-memory` (#520) — портировать схему памяти, RAG — NEW wave |
| Observability (tok/s, TTFT, телеметрия) | **REUSE** | `crates/drm-obs` (#523), `monitor.rs` loopback API, `TelemetryPanel.tsx` |
| Patch engine (crash-recoverable, TX_LOCK, expected_sha) | **NEW** | нет аналога; применимость к portable-обновлениям — отдельное решение (сейчас `portable_update.ps1`) |
| Screen/voice/MCP/plugins/sandbox | **EXCLUDE** | вне local-only scope Studio (см. гейт-матрица G2/G4–G6 N/A) |
| Skin/visual движок | **NEW в Studio** | `packages/visual` — своего нет в drmAIcu; наоборот, Studio → drmAIcu |

## 5. Duplicates / пересечения

- SSE-стриминг чата есть в обоих (drmAIcu консоль SSE, Studio `localStream.ts`) — единый контракт envelope возможен через `drm-contracts`.
- Updater: drmAIcu rollback/updater vs Studio portable_update — разные механизмы, дублирование низкое.
- Telemetry: оба пишут tok/s/TTFT — формат метрик стоит свести в `drm-contracts::dto`.

## 6. Dependency map (предлагаемая)

drmAIcu router/providers → Studio `drm-llm`/`drm-router` → `drm-composition` (Core) → desktop IPC. Memory → `drm-memory` → `drm-storage`. Obs → `drm-obs` → monitor.rs. Contracts общие → `drm-contracts`.

## 7. Exclusions (out of scope миграции)

Screen guardrails/UIA, voice ASR/TTS, MCP marketplace, sandbox, cloud-провайдеры (Groq/OpenRouter/etc.) — только как opt-in fallback после WP A4. Plugin API drmAIcu — не переносится.

## 8. Proposals для Lead (не применены)

- `docs/product/TASKS.md`: добавить wave «Migration drmAIcu»: пункты ADAPT router-policy, REUSE model-manager концепции, NEW patch-engine ADR.
- `roadmap.json`: добавить WP A8 → completed (этот аудит), связь с #513 (providers wave 2).

## 9. Next wave

WP A4 (#513, providers/router/failover) — BLOCKED до валидации зависимостей Lead; первым кандидатом — порт `router/policy.json` schema в `drm-router`.

## 10. Handoff

Один branch `vibe/wp-a8-migration-audit-eafe10`, один Draft PR, docs-only. Main не изменён напрямую, CAS force=false, self-acceptance нет, релиз не публикуется. Windows/Vulkan проверки NOT_RUN (не выполнялись).
