# Release Scope Manifest — v0.1.13

**Дата:** 2026-12-22
**Владелец:** dreamkinRU
**Коммит:** `cb7ce5e` (тег `v0.1.13`)
**Статус:** PUBLISHED — релиз опубликован 2026-12-22T20:52:13Z, owner decision «ДА» зафиксирован в ROADMAP (commit `1f2ec76`)

---

## 1. Release ID

- **Версия:** v0.1.13
- **Тип:** Portable ZIP (candidate-not-accepted → owner-accepted partial scope)
- **Платформа:** Windows 10/11 x64

## 2. Включено в scope (Included Capabilities)

| Capability | Статус | Evidence |
|------------|--------|----------|
| Локальный GGUF чат (CPU/Vulkan) | ✅ В scope | Product First v0.1.12, owner acceptance |
| Portable ZIP + one-click updater | ✅ В scope | PR #193, CI desktop-candidate |
| Skin Engine (смена темы без перезапуска) | ✅ В scope | Chromium p95 45.6ms, 0/30 >100ms |
| Loopback monitor (браузерный) | ✅ В scope | PR #277, M1–M4 |
| SQLite история чатов | ✅ В scope | CORE-03, owner acceptance |
| Stop/отмена генерации | ✅ В scope | PR #269, owner acceptance |
| Qwen3.8 wire fix (thinking budget) | ✅ В scope | PR #280, merged 2026-12-22 |

## 3. Исключено из scope (Excluded / Deferred)

| Capability | Причина | Условие возврата |
|------------|---------|------------------|
| Protected inference (AppContainer/DRMF) | R1 SEC-01/TRUST-01 не закрыты | После закрытия #283 |
| Плагины (DPS/PLG-01) | G6 scope | После G4-CLOSE |
| drmRecovery (REC-01) | G6 scope | После G4-CLOSE |
| Cross-engine (Strata/mistral.rs) | G4 scope | После G3 closure |
| Model catalog/download (MOD-01…03) | G4 scope | После G3 closure |
| Qwen3.8 native decoder fix | Требует правок в `tools/llama-native/src/lib.rs` | Отдельная задача, не блокер |
| G4–G6 gates | Full platform scope | Не применимы к 0.x |

## 4. Применимые гейты (Applicable Gate Subset)

Согласно ACCEPTANCE.md: *"For a partial 0.x scope, record specific applicable subset without claiming full later gate."*

| Gate | Статус для v0.1.13 | Обоснование |
|------|-------------------|-------------|
| **G0** | 🟡 PARTIAL → ACCEPTED (owner) | Branch protection настроена (ruleset 30260524). Роли: владелец совмещает все роли. 109 решений: accepted by owner 2026-12-22. |
| **G1** | ✅ PASS (code-level) | Core build/test/clippy/fmt PASS в CI. Формальное закрытие — owner decision. |
| **G2** | ⚪ NOT APPLICABLE | Protected inference исключен из scope. Local resident path не требует AppContainer/DRMF. |
| **G3** | 🟡 PARTIAL → ACCEPTED (owner) | Локальный чат работает (owner acceptance v0.1.12). Формальный CHAT-06 gate для protected path — NOT APPLICABLE для local-only scope. |
| **G4–G6** | ⚪ NOT APPLICABLE | Full platform scope, deferred. |
| **R1** | ⚪ NOT APPLICABLE | Protected path исключен из scope v0.1.13. Возвращается при расширении scope. |

## 5. Принятые риски (Security Risk Dispositions)

| Риск | Disposition | Владелец |
|------|-------------|----------|
| Protected inference не тестирован | ACCEPTED — не входит в scope v0.1.13 | dreamkinRU |
| Qwen3.8 native decoder reasoning-only | ACCEPTED — wire fix применён, native fix отложен | dreamkinRU |
| Нет независимого ревьюера (単一 owner) | ACCEPTED — owner совмещает роли | dreamkinRU |
| Windows runner с GPU не подключён к CI | DEFERRED — R1 тесты не требуются для local-only scope | dreamkinRU |

## 6. Обязательные проверки перед публикацией

- [x] CI Fast + Production зелёные на main
- [x] `cargo test --workspace --locked` PASS
- [x] `npx tsc --strict --noEmit` PASS
- [x] Branch protection активна (ruleset 30260524)
- [x] P0 issue #259 wire-фикс vlit (PR #280)
- [x] P0 issue #225 (чат GGUF регрессии) — закрыт 2026-12-22 (PR #228)
- [x] Owner explicit release decision — «ДА», релиз опубликован (commit `cb7ce5e`, ROADMAP commit `1f2ec76`)

## 7. План публикации — ВЫПОЛНЕН 2026-12-22

1. [x] Закрыть #225 (чат GGUF регрессии) — issue закрыт
2. [x] Владелец подтверждает этот манифест — decision «ДА» (ROADMAP, commit `1f2ec76`)
3. [x] Обновить версию в `apps/desktop/src-tauri/tauri.conf.json` → `0.1.13` — commit `cb7ce5e`
4. [x] Merge в main → CI публикует релиз автоматически — release published 2026-12-22T20:52:13Z github-actions[bot]
5. [x] Владелец проверяет артефакт и отмечает release как accepted — digest'и assets сверены с `SHA256SUMS.txt` (ревью 2026-12-22), совпадают

### Post-release note (ревью 2026-12-22)

- Fix'ы PR #250 (`624e744`) и PR #290 (`24bfc7e`) влиты в main **после** тега `cb7ce5e` и в артефакты v0.1.13 **не вошли** — войдут в следующий релиз.
- На `624e744` зафиксирован Fast/browser FAIL (Playwright `Locator.click` timeout, run 51170353809); на `24bfc7e` после PR #290 Fast и Production зелёные (runs 51172879663, 51172879802).

## 8. Откат (Rollback)

- Предыдущий стабильный: v0.1.12
- Updater блокирует downgrade (проверено в v0.1.10 acceptance)
- При критическом баге: владелец публикует v0.1.12.1 hotfix или откатывает через GitHub Releases UI

---

**Решение владельца:** ДА — релиз опубликован 2026-12-22T20:52:13Z (запись в ROADMAP, commit `1f2ec76`; release commit `cb7ce5e` co-authored by dreamkinRU).
**Подпись владельца:** _________________  **Дата:** _________________  *(живая подпись владельца — заполняется владельцем лично)*
