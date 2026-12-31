# WP A7 status — Ecosystem integration: Builder & GitUniverse audit (#516)

Дата: 2026-12-30 · Сессия: `vibe/wp-a7-ecosystem-eafe10` · Scope: external adapters only, docs-only в drmLLMstudio. Builder/GitUniverse не изменяются.

## 1. Audit Builder (`dreamkinRU/drmBuildManager`)

- Portable-сборщик **drmLLMstudio** (и самого себя) для Windows 10 x64: выбор корня репо, профиль, целевой SHA, чистый worktree для подтверждённой сборки, «Собрать и запустить» (Fast по умолчанию / Production).
- Запуск EXE — только по проверенному **run manifest** (SHA + профиль + хэши результатов); «компиляция ≠ продуктовая приёмка».
- Каналы обновления Stable `latest` / opt-in `preview`, SHA-256 + размер + состав + fingerprint манифеста, downgrade запрещён; updater **не** подписан криптографически (owner decision по доверию/SmartScreen отдельно).
- Связь с нами: Builder #45/#46 — потребитель нашего native build contract (#354, PR #555); наш `NATIVE_BUILD_REQUEST_v2.md` — вход для него.

## 2. Audit GitUniverse (`dreamkinRU/drmGitGraf`)

- Экспериментальный дом для drmSmartBtn и Target State Execution: offline planning/diagnostics (dependency_graph, affected, batch, preflight, ci_metrics), тесты `tests/`.
- **Явно не** является задеплоенным компонентом, автономным GitHub-паблишером или CI-заменой; writes требуют authorized host. PR #155 (drmLLMstudio) — draft с lease/CAS coordination, код **не копировать**; lease ≠ publication authority.

## 3. Launch contract (proposal, v1)

Studio ↔ Builder adapter, read-only discovery + explicit launch:

```json
{
  "schema": "drm.ecosystem-launch.v1",
  "projectId": "drmLLMstudio",
  "revision": "<40-hex commit SHA of the Studio repo>",
  "profile": "fast | production",
  "actions": ["discover", "build-launch", "build-status", "logs-artifacts"],
  "invariants": [
    "exact revision pinned before build; local changes preserved or clean worktree",
    "run only via verified run manifest (SHA+profile+hashes)",
    "no writes to Builder/GitUniverse repos from Studio side",
    "GitUniverse preflight is advisory only; publication authority stays with authorized host"
  ]
}
```

- **discovery**: enumerate Builder profiles + last verified manifest (availability).
- **build-launch**: request build at exact revision; returns build ID.
- **build-status / logs-artifacts**: poll status, fetch logs/artifact pointers (Actions artifacts / local evidence dirs).
- **version compatibility**: Builder profile declares min/max supported Studio version range; mismatch → refuse launch (fail-closed).

## 4. Blocked / next

- Real adapter code (HTTP/CLI bridge to Builder) — после owner approval контракта и выделения transport.
- GitUniverse integration — только как advisory preflight; publisher fencing пока unresolved (см. README drmGitGraf).

## Evidence

- Аудит по README/ROADMAP обоих репозиториев (read-only clones), без изменений в них.
- Targeted tests: нет (docs-only tranche); contract schema tests — следующий транш вместе с adapter code.
