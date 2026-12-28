# Ревью спринта S8 — 2026-12-27/28 (v0.1.29 → v0.1.34)

**Статус: все релизы PUBLISH (owner-approved), CI main зелёный.**

## Что вошло

| Версия | Содержание | PR |
|---|---|---|
| v0.1.29 | drmAIcu glass design language: glassmorphism панелей, акцентное свечение, крупная «светящаяся» типографика метрик; economy/forced-colors без blur | #432 |
| v0.1.30 | Фикс таймаута апдейтера: в WinPS 5.1 `-TimeoutSec` покрывал всё тело ответа; retry ×3 по 900 с, API ×3 по 60 с | #434 |
| v0.1.31 | Панель «Скины» на Центр управления: карточки пресетов, клик = мгновенное применение целиком | #436 |
| v0.1.32 | Watchdog: если `app.exit(0)` после staged-обновления не завершил процесс, флаги `updating`/`stopping` снимаются через 15 с — модель снова выбирается | #438 |
| v0.1.33 | Модульный рантайм в Stable: воркер собирается с `LLAMA_BUILD_SHARED_LIBS=1`, релиз несёт 6 dll + тонкий worker exe (0.8 МиБ вместо 47 МиБ); живой прогресс загрузки (`portable-update-progress`) | #440, CI-фиксы #442/#443 |
| v0.1.34 | Фикс «Incomplete modular release»: `drm-shaders.pack` опционален, обязательны 6 dll; канал обновлений определяется по встроенному тегу | #444 |
| — | CI: кеш cmake-дерева modular-сборки + sccache-лаунчеры; PR без native-изменений не пересобирает воркер | #446 |

## Ревью по находкам

- **Дизайн (было «только разукраски»)**: теперь это дизайн-язык целиком — glassmorphism, акцентные свечения, метрики 1.7em, дашборд-обзор с метриками/таймерами/скинами/консолью. Соответствие референсам drmAIcu — визуально, owner проверил на Win10.
- **Апдейтер**: три реальных бага за спринт (таймаут скачивания, залипшие флаги admission, modular-чек по pack). Все закрыты с тестами; bootstrap на v0.1.34 — ручная установка один раз (updater зашит в exe).
- **Модули**: Stable теперь модульный; differential-апдейты качают только изменившиеся dll/exe. Объём первого перехода ~55 МиБ, далее — единицы МиБ.
- **Скорость CI**: modular-сборка больше не платит 8–12 минут на каждый PR — кеш exe+dll и cmake-дерева, sccache.

## Evidence

- PR #432–#446: все required checks green (engineering, Scope, browser, Core/Windows, desktop).
- `test_portable_update.ps1` на WinPS 5.1: все PASS.
- Релизы: v0.1.29…v0.1.34 опубликованы, v0.1.34 — Latest.
- Физический прогон обновления по кнопке: PASS (owner, Win10 + RX 7800 XT, 2026-12-28).

## Автоматический diff релизов

- [Markdown-sводка v0.1.29 → v0.1.34](RELEASE_DIFF_v0.1.29_v0.1.34.md)
- [Machine-readable JSON](RELEASE_DIFF_v0.1.29_v0.1.34.json)
- Compare API дал 35 commits, 18 changed files и 12 явных PR references (#434–#445); version patch: `0.1.29 → 0.1.34`. Direct/release commits без явной PR-ссылки перечислены отдельно и не приписываются PR угадыванием.

Команда генерации:

```bash
python3 scripts/release_diff.py --repository dreamkinRU/drmLLMstudio --base v0.1.29 --head v0.1.34 --generated-at 2026-12-28T11:20:38.249Z --output-json docs/quality/RELEASE_DIFF_v0.1.29_v0.1.34.json --output-md docs/quality/RELEASE_DIFF_v0.1.29_v0.1.34.md
```

## Открыто / ограничения

- #159 (R1 protected inference) — BLOCKED, вне scope.
- #354 (hermetic compile) — owner gate.
- Первый переход на модульный рантайм (≤ v0.1.33 → v0.1.34) — вручную один раз.
- `drm-shaders.pack` не поставляется в Stable (опционален, воркером не читается).

---

## Дополнение: закрытие задач S9 (2026-12-28, позже)

Агенты закрыли все 17 задач из плана (PR #479 — UI #462–#470, PR #482 — CI #471–#478):

- **Core (ранее, #449–#458):** health-monitor, fault-инъекция миграций, backup/restore, DRMF fuzz, GGUF projectors, worker bounds, cancel ordering, stage timings, registry mutation, R1 design doc.
- **UI (#479):** чат в drmAIcu-стиле, анимация темы, контраст-аудит, палитра, фильтры уведомлений, virtual scroll, code-блоки, mobile 390px, UI_ACCEPTANCE.
- **CI (#482 + мои фиксы):** path-based jobs, release-чеклист, semgrep, cache hygiene, flake-watch, release_diff, latency-алерт; hermetic offline worker build зелёный (firewall-блок теперь только на toolchain — blanket Any-block рвал heartbeat раннера, #461: latency gate переведён на p95 ≤ 200 мс).
- Роадмап: S09-07/08/09/10 отмечены «Есть». Issues #471–#478 закрыты, #354 дополнен evidence.

**Осталось:** owner gates #159 (R1, дизайн готов) и #354 (hermetic — evidence в CI готово, owner решение). Main зелёный, открытых PR нет.
