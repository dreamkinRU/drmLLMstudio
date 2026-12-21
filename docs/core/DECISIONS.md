# Core — реестр технологических решений

Источник: утверждения владельца в проектных обсуждениях 8–9 декабря 2026. 109 APPROVED из 110 пунктов; S06-10 формально OPEN. Это не свидетельство реализации. S10-10 и S11-10 разрешают развитие архитектуры без полной заморозки. Существенные изменения требуют согласования; не считать S06-10 отдельно утверждённым. S06-03 уточняет S01-01: все способы интеграции равноправны, порядок эталонных движков сохраняется. S08-03 именно B, не рекомендованный C. S04-01/02 именно C. История сохраняется.

## Спринт 1 — Базовые технологии

| ID | Решение | Статус |
|---|---|---|
| S01-01 | C — Native Engine Platform | APPROVED |
| S01-02 | B — Adaptive Streaming | APPROVED |
| S01-03 | A — rusqlite + Storage Worker | APPROVED |
| S01-04 | B — Multi-format Core | APPROVED |
| S01-05 | B — Hybrid VRAM + RAM | APPROVED |
| S01-06 | C — Quality-Aware Quantization | APPROVED |
| S01-07 | B — Universal Cache Control | APPROVED |
| S01-08 | B — Quality Regression Suite | APPROVED |
| S01-09 | A — reqwest + rustls | APPROVED |
| S01-10 | B — Core + Reference Engines | APPROVED |

## Спринт 2 — Библиотеки и интеграции

| ID | Решение | Статус |
|---|---|---|
| S02-01 | B — llama-cpp-2 + собственный адаптер | APPROVED |
| S02-02 | B — llama.cpp + Strata → mistral.rs | APPROVED |
| S02-03 | B — Versioned Engine Packages | APPROVED |
| S02-04 | B — Native Tokenizer + Universal Contract | APPROVED |
| S02-05 | B — Lightweight Format Readers | APPROVED |
| S02-06 | B — Measured Placement Planner | APPROVED |
| S02-07 | B — sysinfo + Native GPU Adapters | APPROVED |
| S02-08 | B — Controlled Context Window | APPROVED |
| S02-09 | B — tracing + Bounded Diagnostics | APPROVED |
| S02-10 | B — Performance & Quality Gate | APPROVED |

## Спринт 3 — Исполнительная архитектура

| ID | Решение | Статус |
|---|---|---|
| S03-01 | B — Worker per Loaded Model | APPROVED |
| S03-02 | B — Persistent Model Session | APPROVED |
| S03-03 | B — Capability-Based Contract | APPROVED |
| S03-04 | B — Typed Control + Adaptive Data Stream | APPROVED |
| S03-05 | B — Per-Model Scheduler | APPROVED |
| S03-06 | B — Graceful Cancellation + Escalation | APPROVED |
| S03-07 | B — Adaptive Flush | APPROVED |
| S03-08 | B — Incremental Checkpoints | APPROVED |
| S03-09 | B — Verified Prefix Reuse | APPROVED |
| S03-10 | B — Portable Conversation | APPROVED |

## Спринт 4 — Управление моделями

| ID | Решение | Статус |
|---|---|---|
| S04-01 | C — Deep System Discovery | APPROVED |
| S04-02 | C — Manual Registration | APPROVED |
| S04-03 | B — Universal Catalog Adapters | APPROVED |
| S04-04 | B — Resumable Download Manager | APPROVED |
| S04-05 | B — Verified Engine Packages | APPROVED |
| S04-06 | B — Flexible Storage Roots | APPROVED |
| S04-07 | B — Layered Configuration | APPROVED |
| S04-08 | B — Controlled Updates | APPROVED |
| S04-09 | B — Lightweight Session Restore | APPROVED |
| S04-10 | B — Cross-Engine Acceptance | APPROVED |

## Спринт 5 — Структура ядра

| ID | Решение | Статус |
|---|---|---|
| S05-01 | B — Domain-Oriented Workspace | APPROVED |
| S05-02 | B — Architecture Fitness Tests | APPROVED |
| S05-03 | B — Typed Composition Root | APPROVED |
| S05-04 | B — Rust Source of Truth | APPROVED |
| S05-05 | B — Hybrid Communication | APPROVED |
| S05-06 | B — Domain-Owned State | APPROVED |
| S05-07 | B — Structured Error Contract | APPROVED |
| S05-08 | B — Immutable Execution Snapshot | APPROVED |
| S05-09 | B — Minimal Bootstrap + Lazy Activation | APPROVED |
| S05-10 | B — Progressive Architecture Gates | APPROVED |

## Спринт 6 — Архитектурное ревью

| ID | Решение | Статус |
|---|---|---|
| S06-01 | B — Single Owner Architecture | APPROVED |
| S06-02 | B — Minimal Crate Creation + Complexity Control | APPROVED |
| S06-03 | C — Universal Integration Platform | APPROVED |
| S06-04 | B — Resource Reservation Contract | APPROVED |
| S06-05 | B — Lossless Text + UI Snapshots | APPROVED |
| S06-06 | B — Three-Level Product Scope | APPROVED |
| S06-07 | B — Progressive Gates G0–G6 | APPROVED |
| S06-08 | B — Unified Rule Registry + Fitness Tests | APPROVED |
| S06-09 | B — Just-in-Time Technology Selection | APPROVED |
| S06-10 | OPEN — формально не выбрано; по существу регулируется S10-10, не считать отдельным утверждённым ответом | OPEN |

## Спринт 7 — First Console

| ID | Решение | Статус |
|---|---|---|
| S07-01 | B — Typed Operation Contract | APPROVED |
| S07-02 | B — Progressive Artifact Verification | APPROVED |
| S07-03 | B — Domain-Oriented Relational Schema | APPROVED |
| S07-04 | B — Hybrid Framed Protocol | APPROVED |
| S07-05 | B — Controlled Model Switching | APPROVED |
| S07-06 | B — Model-Aware Generation Profiles | APPROVED |
| S07-07 | B — Priority Context Builder | APPROVED |
| S07-08 | B — Sequenced Deltas + Snapshot Fallback | APPROVED |
| S07-09 | B — Adaptive Checkpoints | APPROVED |
| S07-10 | B — Tiered Reference Suite | APPROVED |

## Спринт 8 — Производительность и качество

| ID | Решение | Статус |
|---|---|---|
| S08-01 | B — Hardware-Aware CPU Profiles | APPROVED |
| S08-02 | B — Measured GPU Backend Selection | APPROVED |
| S08-03 | B — Measured Tensor Placement | APPROVED |
| S08-04 | B — Native Adaptive Expert Cache | APPROVED |
| S08-05 | B — Measured Quality-to-Memory Profiles | APPROVED |
| S08-06 | B — Verified KV Cache Profiles | APPROVED |
| S08-07 | B — Measured Native Speculation | APPROVED |
| S08-08 | B — Measured Memory Loading | APPROVED |
| S08-09 | B — Performance-Isolated UI Pipeline | APPROVED |
| S08-10 | B — Bounded Multi-Objective Optimization | APPROVED |

## Спринт 9 — Надёжность

| ID | Решение | Статус |
|---|---|---|
| S09-01 | B — Layered Test Architecture | APPROVED |
| S09-02 | B — Deterministic Fault Injection | APPROVED |
| S09-03 | B — Activity-Aware Health Monitoring | APPROVED |
| S09-04 | B — Verified Transactional Migrations | APPROVED |
| S09-05 | B — Backup + Restore Verification | APPROVED |
| S09-06 | B — Verified Isolation Profiles | APPROVED |
| S09-07 | B — Validation + Targeted Fuzzing | APPROVED |
| S09-08 | B — Verified Supply Chain | APPROVED |
| S09-09 | B — Scope-Based Quality Gates | APPROVED |
| S09-10 | B — Evidence-Based Regression Gates | APPROVED |

## Спринт 10 — План реализации

| ID | Решение | Статус |
|---|---|---|
| S10-01 | B — Vertical Slice Development | APPROVED |
| S10-02 | B — Domain Ownership + Product Manager | APPROVED |
| S10-03 | B — Contract-Based Task Cards | APPROVED |
| S10-04 | B — Isolated Worktrees + Controlled PR | APPROVED |
| S10-05 | B — Dependency-Aware Task Graph | APPROVED |
| S10-06 | B — Evidence-Based Completion | APPROVED |
| S10-07 | B — Rule-Based Multi-Scope Review | APPROVED |
| S10-08 | B — Structured Engineering Knowledge Base | APPROVED |
| S10-09 | B — Controlled Experiment Lifecycle | APPROVED |
| S10-10 | B — Approved Decisions + Implementation Discovery | APPROVED |

## Ранее согласованные основы

- Новый самостоятельный продукт, без наследования кода, CI и зависимостей drmAIcu. Rust First, React/TypeScript/Tauri 2; S11-09: последовательные публичные релизы 0.x до v1.0; номер первого выпуска не назначен.
- 12 логических фундаментальных ролей: Runtime, Contracts, Registry, Lifecycle, Policy, Scheduler, Events, State, Storage, Resources, Diagnostics, Recovery Interface. Модульный монолит, выборочная изоляция workers, независимый Visual.
- Adaptive Engine Platform, Resource Simulator на собственных измерениях, Manual Optimization; без скрытых изменений качества, автоматических платных fallback или обязательной LLM при запуске.
- Universal Plugin Platform / DPS (.drmplugin), независимый drmRecovery с локальными копиями и GitHub Lite read-only; минимальная согласованность данных остаётся в Core. sandboxrs-windows по умолчанию, Microsoft MXC выбираемый backend. Недоверенные процессы только при подтверждённой OS-изоляции.
- Deep System Discovery по запросу, offline first; ручная регистрация, use-in-place допустимо; никаких автоматических копирований/удалений или Smart Deduplication. Hybrid VRAM + RAM, SSD-offload только исследование.
- .drmskin, независимый Visual Runtime, без обязательных AI/LLM в редакторе и 3D/WebGL. Визуальные решения и эталоны ведёт Visual; не подменять их этим реестром.
- Не возвращать интерактивный симулятор аварий; Recovery/Security Lab — реальные инженерные испытания. Plugin SDK, LPAC, расширенные security profiles, глубокая форензика весов и drmAgentVisial — backlog.

## Спринт 11 — заключительные инженерные решения

| ID | Решение | Статус |
|---|---|---|
| S11-01 | B — Dedicated Product Manager | APPROVED |
| S11-02 | C — GitHub Projects + Issues + Engineering Registry | APPROVED |
| S11-03 | B — Hardware-Compatible Windows Platform | APPROVED |
| S11-04 | B — Owner Hardware + Hybrid Test Infrastructure | APPROVED |
| S11-05 | B — Versioned Reference Model Suite | APPROVED |
| S11-06 | B — Master Technical Specification + Domain Specifications | APPROVED |
| S11-07 | B — Shared Contract First + Joint Review | APPROVED |
| S11-08 | B — Protected Main + Delegated Review | APPROVED |
| S11-09 | C — Incremental Public Releases | APPROVED |
| S11-10 | B — Final Specification + Progressive Implementation Discovery | APPROVED |

S06-10 остаётся исторически OPEN, resolved-by S10-10/S11-10; отдельный ответ не выдумывать. S11-09 заменяет прежнюю неопределённость номера первого релиза. MTS: [SPECIFICATION](../SPECIFICATION.md).
## Уточнение S06-01 (2026-12-21, issue #236, вариант B подтверждён владельцем)

Применение утверждённого «S06-01 B — Single Owner Architecture» к двум режимам исполнения:
каждый процесс модели имеет ровно одного владельца в своём домене; двойное владение одним PID запрещено.

- **Локальный CPU-режим (Product First):** процессы принадлежат desktop host
  (LocalInference/ResidentWorker, apps/desktop/src-tauri). Core владеет только персистентностью
  (DurableChat/SQLite через start_process_local_chat) и НЕ регистрирует локальные процессы
  в WorkerSupervisor/generations. Закреплено регресс-тестом
  `local_chat_does_not_register_processes_in_core` (cfg(windows), Core/Windows CI).
- **Protected-режим:** процессы принадлежат Core (WorkerSupervisor + llm_quarantine);
  host ими не владеет. bind_generation_worker на момент уточнения — #[allow(dead_code)],
  protected-путь ещё не живой.
- **Shutdown локального пути:** Host::stop обязан вызывать LocalInference::stop_all() ДО
  Core::shutdown(); локальные процессы невидимы для shutdown-gate Core. Порядок зафиксирован
  комментарием в apps/desktop/src-tauri/src/main.rs и покрыт существующим self_check.
- **Отмена:** локальные генерации отменяет LocalInference::cancel (проверка
  session/generation/epoch), protected — Core policy; смешение authority запрещено.
- **Resource-учёт:** локальный режим вне ResourceGovernor (Budget ram_bytes=0 до measured
  planner) — осознанное ограничение Product First, не скрывать за «единым учётом».
- **Пересмотр:** единый владелец (поглощение локального пути WorkerSupervisor) пересматривается
  на G4, когда protected-путь станет живым и measured planner будет доступен.

Доказательства и сравнение вариантов A/B/C: issue #236. Проверка пути каждой модели:
одновременное управление одним PID в коде не обнаружено (2026-12-21).
