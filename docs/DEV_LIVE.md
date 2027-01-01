# Живое обновление интерфейса Studio

DEV открывает React-интерфейс Studio в браузере или в изолированном нативном окне Tauri. База пакета — `develop` `0f99534a5e77c7503f289bf5e40d4527a93292b3`; итоговый HEAD и diff публикуются в Draft PR. Статус — **REVIEW**, без самоприёмки и публикации.

## Границы режима

- Browser DEV использует синтетический fixture-адаптер и маркер «тестовые данные». Нативный DEV использует существующие chat/session/local-inference IPC-адаптеры и маркер «изолированные данные».
- Node собирает frontend отдельно от процесса Tauri Core. Изменение React, CSS или Visual не перезапускает EXE и не требует Rust/Vulkan compile.
- Нативный DEV запускается только из debug shell с поддержкой `--dev-url`. Release отклоняет DEV-аргументы. Если доверенного debug EXE нет, нужна отдельная разрешённая сборка Tauri/Core; этот документ её не запускает.
- Stable updater, Preview, export IPC и model-download IPC не регистрируются в DEV invoke handler. Соответствующие операции также блокируются в frontend. Stable CSP, capabilities, `main`, Runtime/Shader и каналы выпуска не изменяются.
- DEV не является доказательством работы физического GPU, WebView2, реальной генерации или acceptance 1–2 с.

## Быстрый запуск на Windows 10

Используйте доверенную постоянную копию Studio, Node.js 22+ и уже собранный доверенный debug `drmLLMstudio.exe`. Установка зафиксированных frontend-зависимостей не компилирует Rust:

```powershell
npm ci --prefix apps/desktop --ignore-scripts --no-audit --no-fund
```

Синхронизируйте выбранную `develop` или `feature/*` ветку в отдельную сессию через доверенный Builder. Например, при соседних копиях репозиториев:

```powershell
python -B ..\drmBuildManager\tools\dev\live.py --studio . --session "$env:LOCALAPPDATA\drm-dev\studio"
```

После появления в сессии `ready.json` и каталога `source` запустите сервер и нативное окно:

```powershell
node apps/desktop/dev/live.mjs --session "$env:LOCALAPPDATA\drm-dev\studio" --native "C:\trusted\dev\drmLLMstudio.exe"
```

Сервер печатает capability URL на `127.0.0.1`. Не публикуйте этот URL: случайный префикс является частью локального контроля доступа. Супервизор ждёт 1,2 с, чтобы уже открытое окно могло восстановить соединение, и только затем запускает EXE.

Для browser-only режима `--native` не нужен:

```powershell
node apps/desktop/dev/live.mjs
node apps/desktop/dev/live.mjs --session "$env:LOCALAPPDATA\drm-dev\studio"
```

## Изолированные данные

Для `--native` обязательны общие `--session` и `--dev-session`. Супервизор передаёт их дочернему процессу вместе с:

- `APPDATA=<session>\appdata`;
- `DRM_LLMSTUDIO_DEV_SESSION=<session>`.

Tauri до запуска Core проверяет canonical paths, наличие `<session>\endpoint.json` и совпадение всех трёх путей. При несовпадении процесс завершается с кодом 2. История DEV хранится в `<session>\appdata\drmLLMstudio\history.sqlite3`; Stable SQLite не копируется и не открывается.

`endpoint.json` сохраняет port и random prefix. Повторный запуск сервера использует тот же `http://127.0.0.1:<port>` origin, поэтому DEV localStorage, активная сессия, раскладка и snapshot переживают restart. Занятый port не заменяется случайным молча — сервер останавливается с ошибкой. Повреждённый `endpoint.json` требует новой сессии или явного восстановления, а не молчаливой смены origin.

## Что обновляется горячо

- CSS и темы заменяются через новый hashed stylesheet без замены React module.
- JavaScript и browser Worker меняют общий code hash. Клиент загружает новый DEV entry через dynamic import, размонтирует старый root и монтирует новый без перезагрузки документа.
- Это **module HMR со snapshot**, не React Fast Refresh: состояние hooks не сохраняется автоматически. Перед заменой вызывается `drm-dev-flush`.
- Snapshot сохраняет страницу, вкладку настроек, prompt draft, notifications/console/model/telemetry/rail panels, active/draft theme и component overrides. Существующие механизмы сохраняют layout и `lastSession`; чат и завершённые обороты читаются из изолированной SQLite.
- Несохранённый текст в других полях, открытый dialog, фокус ввода и любая фаза генерации откладывают component swap. Prompt draft входит в snapshot и сам по себе не блокирует замену. CSS может обновиться, пока JS ждёт.
- Ошибка загрузки или mount нового module откатывается к предыдущему bundle. Ошибка build сохраняет последнюю опубликованную generation; повтор одного и того же bad code hash не выполняется бесконечно.

## Frontend, Core и безопасный restart

Супервизор классифицирует изменения:

| Изменение | Действие |
|---|---|
| `apps/desktop/src/**`, `packages/visual/**` | Frontend HMR; restart EXE/Core не требуется |
| `apps/desktop/src-tauri/**` | Требуется restart native shell; нажмите `r` |
| `crates/**`, корневые `Cargo.toml`/`Cargo.lock` | Требуется restart Core; нажмите `r` |

Команда `r` только запрашивает restart. Окно повторно проверяет генерацию (включая раннюю фазу до Stop identity), черновики, dialog и фокус, записывает snapshot и подтверждает request. Только после подтверждения оно вызывает `plugin:window|close`; супервизор запускает тот же EXE с тем же URL и изолированным `APPDATA`. При busy/stale connection запрос отклоняется.

Команда `q` останавливает сервер и idle окно. Во время генерации или ввода окно не убивается автоматически — его нужно закрыть вручную после сохранения. Неожиданный exit не вызывает restart loop; после exit повторный запуск также доступен через `r`.

При потере сервера клиент продолжает polling и восстанавливает соединение на сохранённом endpoint. Уже открытое нативное окно не дублируется новым EXE.

## Задержка

Сервер записывает `sourceAt` при получении новой ревизии или начале watch-sборки. Клиент после фактического mount/CSS apply отправляет `latencyMs = appliedAt - sourceAt` и `buildMs`. В терминал выводится:

```text
DEV_LATENCY kind=component latency=...ms build=...ms source=...
DEV_LATENCY kind=css latency=...ms build=...ms source=...
```

Последние 20 измерений доступны по напечатанному capability URL с суффиксом `metrics`. Время ожидания из-за ввода или генерации входит в `latencyMs`, поэтому такие измерения нужно интерпретировать отдельно. Синтетические unit-значения не являются доказательством цели 1–2 с; физический Windows/WebView2 замер — **NOT_RUN**.

## Состояние 12 шагов

| Шаг | Реализация | Доказательство |
|---|---|---|
| 1. Нативное Tauri окно | Loopback navigate, debug-only dispatch, isolation guard | Rust parser 3/3 PASS; Windows window **NOT_RUN** |
| 2. React HMR | Hashed dynamic module replacement | Client unit PASS; WebView2 **NOT_RUN** |
| 3. CSS и темы | Отдельный stylesheet + theme snapshot | Client/devState unit PASS |
| 4. Компоненты | Mount/unmount, rollback, bad-hash suppression | Client unit PASS |
| 5. Чат | Prompt snapshot + существующая isolated SQLite | Snapshot PASS; real chat/restart **NOT_RUN** |
| 6. Панели | Panel/rail snapshot + существующий layout storage | devState unit PASS |
| 7. Активная сессия | Существующий owned `lastSession` restore в native и DEV fixture | TypeScript/build PASS; native restore **NOT_RUN** |
| 8. Frontend/Core | Отдельные Node и Tauri процессы, DEV `APPDATA` | Supervisor unit PASS |
| 9. Нужен ли restart Core | frontend/shell/core classifier | Native unit PASS |
| 10. Recovery/restart | Stable endpoint, polling, cooperative Tauri close | Client/native unit PASS; physical restart **NOT_RUN** |
| 11. Задержка | source-to-apply metrics и build time | Metrics endpoint unit PASS; 1–2 s **NOT_RUN** |
| 12. Инструкция/доказательства | Этот документ, targeted commands и REVIEW в PR | Ниже; независимое review ожидается |

## Адресные проверки

Из корня репозитория:

```powershell
node --test apps/desktop/dev/client.test.mjs apps/desktop/dev/devState.test.mjs apps/desktop/dev/live.test.mjs apps/desktop/dev/native.test.mjs apps/desktop/dev/native-services.test.mjs
node apps/desktop/node_modules/typescript/bin/tsc -p apps/desktop/tsconfig.json --noEmit
node apps/desktop/node_modules/typescript/bin/tsc -p apps/desktop/dev/tsconfig.json --noEmit
rustc --edition 2021 --test apps/desktop/src-tauri/src/dev_window.rs -o "$env:TEMP\drm-dev-window-tests.exe"
& "$env:TEMP\drm-dev-window-tests.exe"
node --test apps/desktop/tests/*.test.mjs
npm run build --prefix apps/desktop
git diff --check
```

Фактические результаты на Linux Node `v22.24.0`, 2027-01-01: DEV tests **25/25 PASS** (0.785 s), Desktop tests **118/118 PASS** (3.492 s), TypeScript оба project **PASS** (8.105 s), standalone Rust parser/isolation **3/3 PASS** (0.844 s), production UI build **PASS** (7.329 s; Visual 94/94, drmrender 12/12, drmevolution 16/16). `git diff --check` — **PASS**.

**NOT_RUN:** полная компиляция Tauri/Core, реальное нативное окно Windows 10, WebView2 IPC/HMR, реальная генерация и SQLite restart, физический GPU/Vulkan, цель 1–2 с, полная приёмка, тяжёлый CI и публикация. `rustfmt` — **UNAVAILABLE** в установленном toolchain; компонент не устанавливался.
