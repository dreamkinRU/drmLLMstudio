# Studio Live DEV 2.0 — аудит, пути обновления и состояние пакета

Рабочая ветка: `feature/studio-live-dev-v2` от `develop`. База аудита — `develop` после PR #576 (A1), #577 (A3), #578 (A4), #586 (Stable sync) и #588. Документ дополняет [DEV_LIVE.md](../DEV_LIVE.md) и фиксирует фактическое состояние реализации, совместимость с контрактом drmBuildManager Live DEV v2 и изменения пакета Studio Live DEV 2.0. Статус — **REVIEW**, без самоприёмки и публикации.

## 1. Аудит текущей реализации (A1, PR #576)

| Область | Файл | Состояние |
|---|---|---|
| Frontend-сервер, esbuild, polling `ready.json` | `apps/desktop/dev/live.mjs` | Работает; identity (ветка/SHA/версия) и mismatch добавлены в этом пакете |
| HMR-клиент, swap module/CSS, restart handshake | `apps/desktop/dev/client-core.mjs` | Работает; индикатор и mismatch добавлены в этом пакете |
| Native-супервизор, targeted cargo, artifact staging | `apps/desktop/dev/native.mjs` | Работает; stale pending fail-closed добавлен в этом пакете |
| DEV snapshot (страница, панели, тема, draft) | `apps/desktop/src/platform/devState.ts` | Работает; `inferenceSettings` и `threadScroll` добавлены в этом пакете |
| Восстановление состояния React | `apps/desktop/src/hooks/useChat.ts`, `StudioApp.tsx` | Работает; параметры генерации и прокрутка добавлены в этом пакете |
| Изоляция сессии, reparse guards, `running.json` | `apps/desktop/dev/native.mjs` | Без изменений, соответствует contract v2 |
| DEV-индикатор | `live.mjs` `page()` + `client-core.mjs` `report()` | Доработан в этом пакете (ветка, SHA, версия, состояние) |

Подтверждено аудитом как уже реализованное и не требующее изменений: hot-замена CSS/JS без Rust (esbuild + hashed dynamic import), сохранение страницы/раскладки панелей (`drmstudio-layout` + snapshot), сохранение prompt draft, отложенный swap при генерации/вводе/диалоге/фокусе, cooperative restart только после verified artifact и idle lifecycle, изолированные DEV-профили (`--session`, redirect `APPDATA`/`LOCALAPPDATA`, WebView2 data directory), last-good EXE и откат frontend к предыдущему bundle, защита от повторного применения ревизии (`last` SHA, `failedCode`, `restartBlocked`, `buildError`).

## 2. Совместимость с drmBuildManager Live DEV contract v2

Проверено против `drmBuildManager` `develop` (`portable-next/src/dev_mode.rs`, PR #112/#130). Builder — единственный координатор обновлений: он отслеживает ветку, собирает input-digest, классифицирует revision и атомарно публикует `ready.json`. Studio A1 не создаёт второго watcher и не дублирует компиляцию Builder.

### Публикация Builder → Studio (`ready.json`)

| Поле | Builder публикует | Studio `readySession` проверяет | Статус |
|---|---|---|---|
| `contract` | `dbm-dev-contract-v2` | точное совпадение | OK |
| `sourcePath` | `worktrees/<40-sha>` | direct child `worktrees`, canonical, без reparse | OK |
| `kind` | `frontend` / `native` / `runtime` / `metadata` | список значений | OK |
| `changedPaths` | до 50 validated relative paths | ≤50, без `..`/absolute/backslash | OK |
| `branch` | `develop` или `feature/*` | regex + запрет `..`/`.lock` | OK |
| `configSha256` | digest Git config сессии | 64 hex | OK |

### Классификация revision Builder (фактические пути обновления)

`studio_path_kind` (Builder) → действие:

| Изменение | Kind Builder | Путь обновления |
|---|---|---|
| `apps/desktop/src/**`, `packages/visual/**`, `apps/desktop/dev/{main.tsx,fixture.ts,native-services.ts,tsconfig.json}`, `apps/desktop/package*.json` | `frontend` | Builder публикует worktree → Studio esbuild → HMR без Rust и без перезапуска EXE/Core |
| `apps/desktop/src-tauri/**`, `apps/desktop/launch-trust/**`, `crates/**` (кроме `drm-llm`), корневые `Cargo.toml/lock` | `native` | Builder публикует worktree kind `native` → Studio targeted `cargo build --locked --bin drmLLMstudio` → verified artifact → cooperative restart |
| `crates/drm-llm/**`, `tools/llama-native/**` (Runtime/Shader) | `runtime` | Builder **не публикует** новую ready generation; revision остаётся pending до отдельного доверенного handoff. Shader Freeze сохраняется |
| `apps/desktop/dev/*.mjs` (сам супервизор Live DEV) | `runtime` | Builder не публикует; применения правок супервизора требует ручного перезапуска `live.mjs` из доверенной копии. Fail-closed, смешивания не происходит |
| `docs/**`, `tests/**`, `tools/**`, `.github/**`, `TEAM_PROTOCOL.md` и др. | `metadata` | Новая ready generation не создаётся, компиляция не запускается |

Studio-side `classifyChange` (`native.mjs`) согласован с этой таблицей для `changedPaths` из `ready.json`: `runtime` → pending без пересборки, `core`/`shell` → targeted build, `frontend` → только esbuild.

### Status Studio → Builder (`running.json`, schema `dbm-dev-running-v1`)

| Поле | Studio пишет | Builder валидирует | Статус |
|---|---|---|---|
| `schema`/`contract`/`project` | константы v1/v2 | точное совпадение | OK |
| `state` | `running` / `pending` | список + fail-closed | OK |
| `kind` | `frontend` / `native` | список | OK |
| `sourceSha`/`readySha` | SHA ready generation | exact/stale SHA; pending и running должны совпадать с `published_sha` | OK; в этом пакете Studio сама отклоняет stale status (раньше могла записать pending со старым `sourceSha`, который Builder отклонял как ошибку) |
| `generation` | monotonic `max(requested, previous+1)` | монотонность, `> 0`, повтор игнорируется | OK |
| `revision` | integer ≥ 0 | default 0 | OK |
| frontend running | `bundleSha256`, `cssSha256` после esbuild digest | 64 hex | OK |
| native running | `artifactPath` (contained), `artifactSha256` | containment + повторный SHA-256 файла | OK |
| pending | sanitized `error` | не меняет `running_sha`/`last_good_sha` | OK |

Builder независимо перепроверяет native/frontend input digest между `running_sha` и `published_sha`: frontend status не подтверждает pending native и наоборот. `compile_count` Builder считает только свои Cargo-сборки; A1 native compilation отдельна. Несовместимость не обнаружена; изменений Builder не требуется (см. раздел 7).

## 3. Что изменено в пакете Studio Live DEV 2.0

1. **Параметры генерации переживают HMR и перезапуск** (задача 6): `inferenceSettings` (backend, контекст, max tokens, потоки, GPU-слои, response mode) сохраняются в DEV snapshot с валидацией (`devInference`) и восстанавливаются при монтировании. Production не затрагивается: запись и чтение snapshot по-прежнему только при `NODE_ENV=development`.
2. **Позиция прокрутки диалога сохраняется** (задача 6): `threadScroll` захватывается на `drm-dev-flush` (перед swap и перед cooperative close) и восстанавливается после загрузки диалога; `followThread` пересчитывается. Открытый диалог по-прежнему не закрывается — swap откладывается, пока диалог открыт.
3. **Компактный DEV-индикатор** (задача 14): badge показывает режим данных, ветку, короткий SHA, версию (из `tauri.conf.json` → `package.json` → `Cargo.toml`) и состояние обновления; полный SHA — в `title`. Состояния: подключение, ожидание исходников, сборка, применено, отложено (генерация/ввод/диалог), ошибка сборки (предыдущая версия сохранена), требуется/ожидает restart, нет связи.
4. **Смена ветки видна, а не игнорируется молча** (задачи 12, 13): при несовпадении ветки/конфигурации/контракта с pinned-сессией server публикует `mismatch` в status, клиент показывает требование отдельной DEV-сессии и не применяет чужой bundle. Пересборка не запускается.
5. **Stale status fail-closed** (задачи 2, 15, 16): `writeDevStatus` отклоняет и `pending`, и `running`, если `sourceSha` не совпадает с актуальным `ready.sha`. Builder больше не получает status, который он обязан отклонить как ошибку; последняя подтверждённая generation сохраняется.
6. **Документация и тесты** (задачи 1–3, 18): этот документ и адресные регрессионные тесты (ниже).

Не изменялось: функциональность чата, визуальный стиль Industrial Glass, Stable, Runtime/Shader-исходники, пользовательские данные, границы модулей и адаптеры, голос/распознавание речи.

## 4. Таблица: что требует перезапуска, что нет

| Изменение | Перезапуск окна/EXE | Пересборка Rust | Сохраняется |
|---|---|---|---|
| CSS, темы (`apps/desktop/src/**`, `packages/visual/**`) | Нет | Нет | Всё состояние, включая генерацию |
| React/visual components, frontend JS | Нет (module HMR со snapshot) | Нет | Страница, панели, draft, диалог (swap отложен), модель, параметры генерации, прокрутка; Core, загруженная модель и inference-соединение не трогаются |
| `apps/desktop/src-tauri/**`, `launch-trust/**`, `crates/**` (Core/Desktop/shell) | Да, cooperative после verified artifact и idle | Да, targeted `--locked --bin drmLLMstudio` | Snapshot + изолированная SQLite + WebView2 data directory; генерация не прерывается — restart откладывается |
| `crates/drm-llm/**`, `tools/llama-native/**` (Runtime/Shader) | Не автоматически | Не автоматически | Revision pending до отдельного доверенного Runtime/Shader handoff; старый worker/EXE не выдаётся за обновлённый |
| `apps/desktop/dev/*.mjs` (супервизор) | Ручной перезапуск `live.mjs` | Нет | Builder классифицирует как `runtime` и не публикует; последняя working version сохраняется |
| Metadata/docs | Нет | Нет | Ready generation не меняется |

Полный перезапуск (native restart или ручной запуск) восстанавливает: страницу, вкладку, панели, rail, тему и overrides, prompt draft, параметры генерации, прокрутку, выбранную модель (через `lastModel` + `selectLocalModel`), активную сессию (`lastSession`) и историю из изолированной SQLite.

## 5. Переключение веток и изоляция (задачи 10–13)

- Одна DEV-сессия Builder привязана к одной ветке (`develop` или конкретная `feature/*`). Переключение на feature-ветку агента и возврат в `develop` выполняется запуском Builder с `--branch <ветка>` и **отдельной папкой сессии** — разным источникам соответствуют разные папки, данные, журнал и кэши.
- Studio pinning: супервизор фиксирует ветку/конфигурацию/контракт первой прочитанной `ready.json`. При несовпадении публикуется `mismatch` (индикатор показывает требование отдельной сессии), сборка и применение не выполняются. Смешивание артефактов разных веток исключено также fingerprint'ами native inputs, SHA worktree `worktrees/<sha>` и staging в уникальные `<session>\revisions\build-*`.
- Автоматическое получение изменений `develop` работает через действующий механизм Builder (poll ветки → input-digest → публикация `ready.json`); второго GitHub watcher в Studio нет.

## 6. Защиты (задача 16) и восстановление (задача 17)

- Повторное применение одной ревизии: server запоминает последний обработанный SHA (успех и ошибка), клиент подавляет повторную загрузку `failedCode`, Builder игнорирует равный `generation`.
- Ошибочный frontend: ошибка esbuild сохраняет последнюю опубликованную generation и пишет pending; ошибка загрузки/mount модуля откатывается к предыдущему bundle; bad code hash не повторяется бесконечно.
- Бесконечные перезапуски: `restartBlocked` не очищается ошибкой; unexpected exit не запускает restart loop; повтор возможен только явной командой `r` после устранения причины; устаревший EXE после exit не перезапускается без verified artifact.
- Восстановление последней рабочей DEV-версии: `lastGoodExecutable` (native), два последних bundle (frontend), isolated data directory и snapshot переживают перезапуск; Builder хранит `last_good_sha` и не меняет его по invalid/pending status.

## 7. Требования к drmBuildManager (для Team Lead)

**Изменения Builder не требуются.** Контракт v2 со стороны Studio выполнен и проверен полем за полем (раздел 2). Опциональные улучшения на стороне Builder, не блокирующие этот PR:

1. В GUI Builder явно показывать, что смена ветки требует новой папки сессии (сейчас это ограничение `Session`, а Studio показывает `mismatch` в своём индикаторе).
2. Рассмотреть отдельный kind для `apps/desktop/dev/*.mjs` (сейчас `runtime`), чтобы сообщение pending точнее описывало «требуется перезапуск супервизора», а не Runtime/Shader profile.

## 8. Проверки пакета (REAL, exact HEAD в PR)

- `node --test apps/desktop/dev/*.test.mjs` — 52/52 PASS (включая новые: identity индикатора, mismatch ветки, `readVersion`, stale pending/running, валидация `inferenceSettings`/`threadScroll`).
- `node --test apps/desktop/tests/*.test.mjs` — 118/118 PASS.
- `tsc --noEmit` для `apps/desktop/tsconfig.json` и `apps/desktop/dev/tsconfig.json` — PASS.
- `npm run build --prefix apps/desktop` — PASS (Visual unit gates, tsc, build, skin:build).
- `git diff --check` — PASS.
- `node --test tools/qa/drm-acceptance.static.test.mjs` — 23/24; единственный FAIL (`TEAM_PROTOCOL связывает six PR...`, ожидание `Author handoff...`) **pre-existing**: воспроизводится на нетронутом `develop` (файл `TEAM_PROTOCOL.md` пакетом не изменялся, меняли его PR #588). Не является регрессией этого пакета.

**NOT_RUN:** реальная Windows 10/WebView2 навигация и IPC, физический RX 7800 XT/Vulkan, реальная генерация и SQLite restart, реальная targeted cargo-сборка Tauri/Core, цель 1–2 с, Runtime/Shader handoff, тяжёлый CI и Production CI. Source/mock PASS не закрывает физические gates.

## 9. Оставшиеся ограничения

- HMR — module replacement со snapshot, не React Fast Refresh: состояние hooks восстанавливается только через snapshot/preferences/SQLite; несохранённый текст в прочих полях по-прежнему откладывает swap.
- Восстановление прокрутки применяется после первой загрузки диалога; при отсутствии активной сессии прокрутка не восстанавливается (нечего восстанавливать).
- «Frontend running» в `running.json` означает успешный esbuild digest и публикацию bundle; фактическое применение в окне может быть отложено из-за генерации/ввода — это соответствует contract v2, но Builder видит готовность раньше визуального применения.
- Правки супервизора (`apps/desktop/dev/*.mjs`) не применяются горячим путём (Builder kind `runtime`); нужен ручной перезапуск `live.mjs`.
- DEV-индикатор — overlay badge серверной страницы, а не React-компонент Studio; сознательно не затрагивает чат и визуальный стиль.
