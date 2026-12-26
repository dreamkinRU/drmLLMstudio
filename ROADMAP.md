# ROADMAP — drmLLMstudio

> Актуальное состояние: GitHub (issues, PR, releases, Actions) — см. [STATE_SOURCE](docs/engineering/STATE_SOURCE.md).
> Статус на 2026-12-26. Предыдущая версия с историческими деталями сохранена в git history.

## Текущий статус

**Latest Stable:** `v0.1.19` (2026-12-24)
**Held Candidate:** `preview-modular-v0.1.20-745` (pre-release, ожидает решения владельца)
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

- [ ] [#338](https://github.com/dreamkinRU/drmLLMstudio/issues/338) — валидация shared CI cache
  - [x] Пункт 2: cache miss при изменении inputs (PR #340)
  - [x] Пункт 5: security аудит cache keys
  - [ ] Пункт 1: два независимых тестовых PR (PR #340 + #341)
  - [ ] Пункт 3: cold run без кэша
  - [ ] Пункт 4: формальный разбор cold/warm (данные: 10m44s miss vs ~3m hit)
  - [ ] Пункт 6: rollback проверка
- [ ] Решение по `preview-modular-v0.1.20-745` (publish / hold / abort) — требуется явное решение владельца
- [ ] Физическая приёмка Skin Studio на Windows/WebView2

### Приоритет 2: Развитие local-only scope

- [ ] Skin Studio: DnD, больше профилей, Rule Editor
- [ ] Performance Inspector: реальные замеры, предупреждения
- [ ] Loopback Monitor: расширение функций (сейчас read + stop/cancel)
- [ ] One-click differential update: завершение приёмки

### Приоритет 3: Инфраструктура и документация

- [ ] Доперевод документации на русский (~40 EN/MIX файлов осталось, batch 1 merged в #339)
- [ ] Сжатие PNG в `docs/visual/` (4 MB → ~1 MB)
- [ ] Обновление MIX-файлов (ARCHITECTURE.md, DECISIONS.md, TASKS.md — EN секции)

### Вне scope (tracking)

- [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) — R1 protected inference (AppContainer, DACL, TRUST-01). BLOCKED: Windows DACL inheritance flags необратимо меняются при grant/restore. Возврат при расширении scope beyond local-only.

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
