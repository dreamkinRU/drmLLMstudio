# ROADMAP — drmLLMstudio

## DEV → RC → Stable · 1 января 2027

[Общий план и задачи двух групп](docs/DEV_RC_STABLE.md) · [Запуск DEV](docs/DEV_LIVE.md)

Первый этап даёт отдельную вкладку с горячей заменой стилей и автоматической перезагрузкой интерфейса на тестовых данных. Следующие задачи — изолированный нативный профиль, безопасный перезапуск, общая проверка Fast и Production до публикации.

Сведения о Preview ниже относятся к прежнему процессу. История и файлы опубликованных версий сохраняются.

> Актуальное состояние: GitHub (issues, PR, releases, Actions) — см. [STATE_SOURCE](docs/engineering/STATE_SOURCE.md).
> Статус на 2026-12-30. Предыдущая версия с историческими деталями сохранена в git history.

## Стратегическая продуктовая карта (решения владельца 2026-12-29)

[Объединённая дорожная карта Studio + drmAIcu](docs/product/UNIFIED_ROADMAP.md) — 49 утверждённых решений, исключения, зависимости, этапы U01–U09. Стратегический scope не меняет текущие release gates. Исторический снимок ниже сохранён без изменения статусов.

## Текущий статус

**Latest Stable:** `v0.1.47` (2026-12-30, tag `v0.1.47`) — #550 edit-mode rework + Tauri IPC audit + C4; серия v0.1.36…v0.1.47 после #524–#551
**Modular Preview:** [`preview-modular-v0.1.20-745`](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/preview-modular-v0.1.20-745) — опубликован как prerelease; **Stable `v0.1.20`: HOLD**
**Next Stable Notes:** [v0.1.20](docs/releases/v0.1.20.md) — подготовлены; `stable-publish: hold` сохранён
**Scope:** local-only Windows Portable, GGUF inference (CPU/Vulkan)

### Гейт-матрица (partial 0.x scope)

| Гейт | Статус | Комментарий |
|------|--------|-------------|
| **G0** | ✅ ACCEPTED | Spec/contracts accepted, ruleset active |
| **G1** | ✅ PASS | Core code-level, CI зелёный |
| **G2** | ⚪ N/A | Protected inference вне scope (local-only) |
| **G3** | ✅ ACCEPTED | Локальный чат принят владельцем (Windows 10 + RX 7800 XT) |
| **G4–G6** | ⚪ N/A | Full platform scope, deferred |
| **R1** | ⚪ N/A | Protected path, tracking в [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) |

## Продуктовая очередь

### Приоритет 1: Стабилизация текущего scope

- [x] [#338](https://github.com/dreamkinRU/drmLLMstudio/issues/338) — валидация shared CI cache; [финальный разбор](https://github.com/dreamkinRU/drmLLMstudio/issues/338#issuecomment-8095235417)
  - [x] Пункт 1: два full-route PR (#340 + #350); lightweight #341 не засчитан
  - [x] Пункт 2: cache miss при изменении inputs ([PR #340](https://github.com/dreamkinRU/drmLLMstudio/pull/340))
  - [x] Пункт 3: [cold run](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51957879849/job/160644386735) — 15m16s, required tests PASS
  - [x] Пункт 4: same-SHA cold/warm — [15m16s](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51957879849/job/160644386735) vs [3m29s](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51959901518/job/160650629325)
  - [x] Пункт 5: [security аудит cache keys](https://github.com/dreamkinRU/drmLLMstudio/issues/338#issuecomment-8092389803)
  - [x] Пункт 6: rollback disable/enable cache — required checks PASS
- [x] Полный applicable CI и warm-cache readback на финальном `main` `905f390` — PASS
  - [Scope / Route](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51964412422) — `full=true`, `success`
  - [Fast](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51964415851) — `full=true`; engineering, browser и Core / Windows `success`
  - [Production](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51963958123) — `full=true`; desktop 141s, 8 cache hits, native integration 25/25 и GGUF acceptance PASS
- [x] Решение по `preview-modular-v0.1.20-745` / Stable `v0.1.20` — **HOLD подтверждён владельцем** ([#324](https://github.com/dreamkinRU/drmLLMstudio/issues/324#issuecomment-8085698381)); preview остаётся published prerelease, Stable не публикуется
- [x] Физическая приёмка Skin Studio на Windows 10 + WebView2 + RX 7800 XT — **13/13 PASS** ([#365](https://github.com/dreamkinRU/drmLLMstudio/pull/365), runbook `docs/quality/PHYSICAL_ACCEPTANCE_WIN10.ps1`)

### Приоритет 2: Развитие local-only scope — выполнено в спринте 2026-12-26

- [x] Skin Studio: DnD, профили, Rule Editor — [#348](https://github.com/dreamkinRU/drmLLMstudio/pull/348), [#351](https://github.com/dreamkinRU/drmLLMstudio/pull/351), [#353](https://github.com/dreamkinRU/drmLLMstudio/pull/353)
- [x] Performance Inspector: реальные замеры + предупреждения — [#349](https://github.com/dreamkinRU/drmLLMstudio/pull/349), [#352](https://github.com/dreamkinRU/drmLLMstudio/pull/352)
- [x] Loopback Monitor: расширенный read-only API — [#349](https://github.com/dreamkinRU/drmLLMstudio/pull/349), тесты 7/7 PASS
- [x] One-click differential update: evidence приёмки — [#352](https://github.com/dreamkinRU/drmLLMstudio/pull/352)

### Приоритет 3: Инфраструктура и документация

- [x] Русская документация, batches 1–2: [#339](https://github.com/dreamkinRU/drmLLMstudio/pull/339) и [#347](https://github.com/dreamkinRU/drmLLMstudio/pull/347) merged
- [x] Batch 3 general: [#357](https://github.com/dreamkinRU/drmLLMstudio/pull/357) merged
- [x] Batch 3 R1 Strict: [#358](https://github.com/dreamkinRU/drmLLMstudio/pull/358) merged как `7df59d3`; post-merge CI PASS. Independent Strict APPROVED до owner self-merge не записан
- [x] Сжатие PNG в `docs/visual/` (4 MB → ~1 MB): [#356](https://github.com/dreamkinRU/drmLLMstudio/pull/356) merged
- [x] MIX-файлы (ARCHITECTURE.md, DECISIONS.md, TASKS.md): [#359](https://github.com/dreamkinRU/drmLLMstudio/pull/359) merged
- [x] Финальный аудит ссылок на `7df59d3`: 85 Markdown файлов, 551 вхождение; relative files PASS, 7/7 anchors PASS, 229/229 external URL PASS

### Вне scope (tracking)

- [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) — R1 protected inference (AppContainer, DACL, TRUST-01). BLOCKED: Windows DACL inheritance flags необратимо меняются при grant/restore. Возврат при расширении scope beyond local-only.

## Новая очередь (актуально на 2026-12-26)

### Приоритет 1: Следующий стабильный релиз

- [x] Блокеры подготовки закрыты: runbook приёмки в main ([#381](https://github.com/dreamkinRU/drmLLMstudio/pull/381)), verify-release принимает реальный package ([#382](https://github.com/dreamkinRU/drmLLMstudio/pull/382), проверено на v0.1.19 → PASS, 20/20 тестов)
- [x] **Stable `v0.1.20` PUBLISHED** (2026-12-26T17:48:57Z, `2104fac`) — [#384](https://github.com/dreamkinRU/drmLLMstudio/pull/384)
- [x] **Stable `v0.1.21` PUBLISHED** (Latest, 2026-12-26T18:39:52Z, `b1ef83c`) — [#388](https://github.com/dreamkinRU/drmLLMstudio/pull/388): updater fixes #386/#387, verify-release readback PASS. Post-publish gates: real-network updater acceptance на Win10, independent review
- [x] [Release Scope Manifest для v0.1.20](docs/quality/RELEASE_SCOPE_MANIFEST_v0.1.20.md) дополнен: REQ/task IDs, known limitations, фактический `verify-release` и Stable publish-чеклист; applicable Strict evidence, verifier compatibility, publish route и owner decision остаются открытыми
- [x] Публикация Stable v0.1.20 выполнена: draft=false, latest, 6 assets; notes в [v0.1.20](docs/releases/v0.1.20.md)

### Приоритет 2: Native контракт и modular — контракт принят

- [x] [PR #355](https://github.com/dreamkinRU/drmLLMstudio/pull/355) merged — integrity-only контракт + `verify-release` + hermetic plan + static inspection
- [ ] Hermetic Windows native compile + full shader decode — следующий gate [#354](https://github.com/dreamkinRU/drmLLMstudio/issues/354), только после owner approval

### Приоритет 3: Дальнейшее развитие local-only — спринт 4 (2026-12-26) закрыт

- [x] G4-lite model discovery: offline-first скан Ollama/HF/LM Studio + GGUF identity — [#372](https://github.com/dreamkinRU/drmLLMstudio/pull/372)
- [x] Benchmark Lab harness + evidence на RX 7800 XT — [#396](https://github.com/dreamkinRU/drmLLMstudio/pull/396), [BENCHMARK_BASELINE_v0.1.21](docs/quality/BENCHMARK_BASELINE_v0.1.21.md)
- [x] Updater post-publish приёмка (harness + runbook Win10) — [#397](https://github.com/dreamkinRU/drmLLMstudio/pull/397), [UPDATER_ACCEPTANCE_v0.1.21](docs/quality/UPDATER_ACCEPTANCE_v0.1.21.md)
- [x] Resource Simulator (калибровка measured/estimated/unknown/stale) + catalog adapters + resumable downloads + Rule Editor 2.0 — [#398](https://github.com/dreamkinRU/drmLLMstudio/pull/398)
- [x] Lead-аудит спринта 4: dedup/cap в models.rs [#394](https://github.com/dreamkinRU/drmLLMstudio/pull/394), verify-release symlink rejection [#395](https://github.com/dreamkinRU/drmLLMstudio/pull/395)

### Вне scope (tracking)

- [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) — R1 protected inference, BLOCKED

## Репозиторий после чистки (2026-12-26)

| Метрика | До | После |
|---|---|---|
| Веток | 329 | 1 (`main`) |
| CI workflows | 20 | 11 |
| tools/engineering/ | 158 файлов | 23 |
| tools/dispatch/ | 12 файлов | 0 (удалено) |
| diagnostics/ | 8 файлов | 0 (удалено) |
| Открытых PR | 3 | 0 |

Merged cleanup PRs: [#335](https://github.com/dreamkinRU/drmLLMstudio/pull/335), [#336](https://github.com/dreamkinRU/drmLLMstudio/pull/336), [#337](https://github.com/dreamkinRU/drmLLMstudio/pull/337), [#339](https://github.com/dreamkinRU/drmLLMstudio/pull/339), [#340](https://github.com/dreamkinRU/drmLLMstudio/pull/340).

## Архив

Исторические планы и статус-блоки (VIS-01–08 detail, TEL-01–10, G0–G6 detail, релизы v0.1.13–v0.1.14 detail) — в git history до 2026-12-26. Архивные ветки (`archive/web-lite-standalone-2026-12`, `engineering/agent-coordination-v2`) удалены в ходе чистки; код сохранён в git history.

---

**Документация:** [SPECIFICATION](docs/SPECIFICATION.md) · [ACCEPTANCE](docs/quality/ACCEPTANCE.md) · [TASKS](docs/product/TASKS.md) · [DECISIONS](docs/DECISIONS.md) · [DEVELOPMENT_REGULATION](docs/engineering/DEVELOPMENT_REGULATION.md)


## Следующий спринт — спринт 6 (предлагается, main `31c3d1e`)

Спринт 5 закрыт: [#405](https://github.com/dreamkinRU/drmLLMstudio/pull/405) updater hardening, [#406](https://github.com/dreamkinRU/drmLLMstudio/pull/406) discovery UX, [#407](https://github.com/dreamkinRU/drmLLMstudio/pull/407) Benchmark Lab v2 — все merged, CI green; дашборд [#402](https://github.com/dreamkinRU/drmLLMstudio/issues/402) закрыт.

| Приоритет | Задача | База |
|---|---|---|
| P1 | Stable v0.1.22: сборка релиза после спринтов 4–5, owner approval на публикацию | v0.1.21 Latest, #388 route |
| P2 | ~~Физпрогон Benchmark Lab v2~~ **DONE** 2026-12-27 — MEASURED_COMPLETE, [BENCHMARK_BASELINE_v0.1.23](docs/quality/BENCHMARK_BASELINE_v0.1.23.md) (#415) | #407, RUNBOOK_RX7800XT |
| P3 | ~~Physical acceptance нового UI~~ **PASS 20/0/1** 2026-12-27 — [UI_ACCEPTANCE_v0.1.23_RESULT](docs/quality/UI_ACCEPTANCE_v0.1.23_RESULT.md), утилита #417 | #406 |
| track | #159 R1 (BLOCKED), #354 hermetic compile (owner gate) | — |
