# Release Scope Manifest — v0.1.13

**Дата:** 2026-12-22
**Владелец:** dreamkinRU
**Коммит:** TBD (заполняется при публикации)
**Статус:** PROPOSED — ожидает явного одобрения владельца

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
- [ ] P0 issue #225 (чат GGUF регрессии) — **ТРЕБУЕТ ЗАКРЫТИЯ**
- [ ] Owner explicit release decision

## 7. План публикации

1. Закрыть #225 (чат GGUF регрессии)
2. Владелец подтверждает этот манифест
3. Обновить версию в `apps/desktop/src-tauri/tauri.conf.json` → `0.1.13`
4. Merge в main → CI публикует релиз автоматически
5. Владелец проверяет артефакт и отмечает release как accepted

## 8. Откат (Rollback)

- Предыдущий стабильный: v0.1.12
- Updater блокирует downgrade (проверено в v0.1.10 acceptance)
- При критическом баге: владелец публикует v0.1.12.1 hotfix или откатывает через GitHub Releases UI

---

**Подпись владельца:** _________________  **Дата:** _________________
