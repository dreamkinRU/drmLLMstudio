# Живое обновление интерфейса Studio

Актуальный аудит, пути обновления и развитие режима: [Live DEV 2.0](live-dev/studio.md).

DEV открывает React-интерфейс Studio в браузере или в изолированном нативном окне Tauri. База пакета — `develop` `0f99534a5e77c7503f289bf5e40d4527a93292b3`; итоговый HEAD и diff публикуются в PR. Статус — **REVIEW**, без самоприёмки и публикации.

## Границы режима

- Browser DEV использует синтетический fixture-адаптер и маркер «тестовые данные». Нативный DEV использует существующие chat/session/local-inference IPC-адаптеры и маркер «изолированные данные».
- Node собирает frontend через esbuild отдельно от Tauri/Core. Изменение React, CSS или Visual не запускает cargo и не перезапускает EXE.
- Native watcher запускает адресную debug-сборку только для `apps/desktop/src-tauri/**`, `apps/desktop/launch-trust/**` и применимых `crates/**`. Используются desktop manifest, `--locked`, `--bin drmLLMstudio` и отдельный сохраняемый `CARGO_TARGET_DIR` сессии.
- `crates/drm-llm/**` и `tools/llama-native/**` помечаются как `runtime`: автоматическая подмена CPU/Vulkan worker запрещена. Такая revision остаётся pending до отдельной доверенной сборки с явно выбранным Runtime/Shader профилем; старый EXE не выдаётся за обновлённый.
- Нативный DEV запускается только из debug shell с поддержкой `--dev-url`. Release отклоняет DEV-аргументы. Stable updater, Preview, export IPC и model-download IPC не регистрируются в DEV invoke handler и не входят в DEV capability.
- Stable CSP, `capabilities/diagnostics.json`, `main`, Runtime/Shader-исходники, пользовательские данные и существующие кэши не изменяются. DEV не является доказательством работы физического GPU, WebView2, реальной генерации или acceptance 1–2 с.

## Быстрый запуск на Windows 10

Используйте доверенную постоянную копию Studio, Node.js 22+ и уже собранный доверенный debug `drmLLMstudio.exe`. Установка зафиксированных frontend-зависимостей не компилирует Rust:

```powershell
npm ci --prefix apps/desktop --ignore-scripts --no-audit --no-fund
```

Синхронизируйте выбранную `develop` или `feature/*` ветку в отдельную сессию через доверенный Builder. Например, при соседних копиях репозиториев:

```powershell
python -B ..\drmBuildManager\tools\dev\live.py --studio . --session "$env:LOCALAPPDATA\drm-dev\studio"
```

После появления в сессии `ready.json` contract v2 и чистого каталога `worktrees/<sha>` запустите сервер и нативное окно:

```powershell
node apps/desktop/dev/live.mjs --session "$env:LOCALAPPDATA\drm-dev\studio" --native "C:\trusted\dev\drmLLMstudio.exe"
```

Сервер печатает capability URL на `127.0.0.1`. Не публикуйте этот URL: случайный префикс является частью локального контроля доступа. Супервизор ждёт 1,2 с, чтобы уже открытое окно могло восстановить соединение, и только затем запускает EXE.

Для browser-only режима `--native` не нужен:

```powershell
node apps/desktop/dev/live.mjs
node apps/desktop/dev/live.mjs --session "$env:LOCALAPPDATA\drm-dev\studio"
```

### Builder ↔ Studio contract v2

Builder публикует существующий clean worktree и атомарно пишет `ready.json` с `contract: "dbm-dev-contract-v2"`, `sourcePath: "worktrees/<40-lowercase-sha>"`, `kind` и не более чем 50 `changedPaths`. Публикация меняет только `published_sha` и `publication_count`; она не подтверждает запущенный frontend или EXE. Metadata/docs не создают новую generation. Runtime/Shader остаются pending.

A1 использует `readyBefore.sourcePath` для fingerprint, manifest и `cwd` до и после build. `sourcePath` обязан быть direct child сессионного `worktrees`; symlink/reparse ancestors, escape и несовпадение SHA отклоняются. Frontend running статус записывается только после успешного esbuild digest, native — только после verified artifact и fresh native lifecycle.

Атомарный `running.json` mode `0600` имеет `schema: "dbm-dev-running-v1"`, тот же contract, `sourceSha`, `readySha`, monotonic `generation`, `revision`, `state` и `kind`. Frontend добавляет `bundleSha256`/`cssSha256`; native — contained `artifactPath` и `artifactSha256`. Builder проверяет stale SHA, generation, digests, containment и input digest. Invalid/pending status не меняет `running_sha` и `last_good_sha`; ошибка записи status не очищает `restartRequired`.

### Предпосылки targeted native build

Первичный EXE остаётся последним доверенным working artifact. Для последующей native пересборки в `readyBefore.sourcePath` должны быть locked desktop Cargo manifest/lockfile и все Tauri build inputs: `frontendDist`, icons и внешние binary, required by `tauri.conf.json`. Used Rust toolchain и native prerequisites соответствуют `apps/desktop/README.md`.

Супервизор не выполняет `npm ci`, не меняет lockfiles и не собирает Runtime worker. Команда ограничена следующим адресным вызовом:

```text
cargo build --manifest-path <session>/worktrees/<sha>/apps/desktop/src-tauri/Cargo.toml --locked --bin drmLLMstudio
```

`CARGO_TARGET_DIR=<session>/cache/cargo-target` сохраняется между запусками и не очищается. При отсутствующих build inputs или ошибке компиляции текущая старая working version остаётся запущенной, но не помечается обновлённой: revision остаётся pending, а повторный launch старого EXE после exit блокируется.

## Изолированные данные

Для `--native` обязательны общие `--session` и `--dev-session`. Супервизор сохраняет исходные Stable roots и передаёт дочернему процессу:

- `APPDATA=<session>\appdata`;
- `LOCALAPPDATA=<session>\local`;
- `DRM_LLMSTUDIO_DEV_SESSION=<session>`;
- `DRM_LLMSTUDIO_STABLE_APPDATA=<исходный APPDATA>`;
- `DRM_LLMSTUDIO_STABLE_LOCALAPPDATA=<исходный LOCALAPPDATA>`.

Node проверяет `ready.json`, `running.json`, `endpoint.json`, session/`readyBefore.sourcePath` и их существующих предков через `lstat` до чтения или записи; на Windows дополнительно читает `FileAttributes.ReparsePoint` через встроенный PowerShell. Rust до `create_dir_all` и `Host::new` повторно проверяет все предки через `symlink_metadata`; на Windows отклоняется `FILE_ATTRIBUTE_REPARSE_POINT`, поэтому symlink, junction и другие reparse points не проходят даже если canonical target совпадает.

После проверки создаются только прямые дочерние каталоги `<session>\appdata`, `<session>\local` и `<session>\webview`. Canonical containment и непересечение в обе стороны проверяются повторно после создания. Protected Stable roots: `drmLLMstudio` и `local.drm.llmstudio` под исходными `APPDATA`/`LOCALAPPDATA`. При overlap процесс завершается с кодом 2. История DEV хранится в `<session>\appdata\drmLLMstudio\history.sqlite3`; Stable SQLite не копируется и не открывается.

WebView2 получает явный `.data_directory(<session>\webview)` до создания окна, а не умолчанию LocalData Stable. DEV localStorage, active session, раскладка и snapshot переживают restart в этом каталоге. Model catalogs могут читаться из существующих пользовательских cache roots; DEV не копирует и не очищает их.

`endpoint.json` содержит только `port` и `prefix`; Node и Rust требуют точного совпадения с `--dev-url`. Повторный запуск сервера использует тот же `http://127.0.0.1:<port>/<prefix>/` origin. Занятый port не заменяется случайным молча. Повреждённый или symlink/junction endpoint требует явного восстановления или новой сессии.

## WebView и IPC

Tauri 2.8.5 по умолчанию разрешает capability только local app origin. Поэтому native DEV в debug setup добавляет runtime capability `dev-loopback` с:

- `.local(false)` и окном только `main`;
- `.remote(<точный http://127.0.0.1:<port>/ или http://[::1]:<port>/ origin>)`;
- минимальным набором chat/session/local-inference/obs/window/event permissions.

Origin header не содержит random path, поэтому capability привязан к точному scheme/host/port, а HTTP server независимо требует random prefix, exact Host и Origin для каждого запроса. Stable capability остаётся local-only; remote domains в неё не добавляются. Updater, Preview, export и model-download permissions в DEV block отсутствуют и проверяются source-invariant test.

Только для native DEV в mutable in-memory context устанавливается `windows[0].create=false`; окно создаётся из той же config сразу с external DEV URL и isolated data directory. На disk Stable config не меняется. Проверенные API и origin semantics сверены с [Tauri 2.8.5 RuntimeAuthority](https://github.com/tauri-apps/tauri/blob/tauri-v2.8.5/crates/tauri/src/ipc/authority.rs), [CapabilityBuilder](https://github.com/tauri-apps/tauri/blob/tauri-v2.8.5/crates/tauri/src/ipc/capability_builder.rs) и [WebView data directory](https://github.com/tauri-apps/tauri/blob/tauri-v2.8.5/crates/tauri/src/manager/webview.rs).

Реальные Windows 10/WebView2 navigation, IPC allow/deny и HMR — **NOT_RUN**. Source-invariant и standalone Rust tests не заменяют этот gate.

## Что обновляется горячо

- CSS и темы заменяются через новый hashed stylesheet без замены React module и без cargo.
- JavaScript и browser Worker меняют общий code hash. Клиент загружает новый DEV entry через dynamic import, размонтирует старый root и монтирует новый без перезагрузки документа.
- Это **module HMR со snapshot**, не React Fast Refresh: состояние hooks не сохраняется автоматически. Перед заменой вызывается `drm-dev-flush`.
- Snapshot сохраняет страницу, вкладку настроек, prompt draft, notifications/console/model/telemetry/rail panels, active/draft theme и component overrides. Существующие механизмы сохраняют layout и `lastSession`; чат и завершённые обороты читаются из изолированной SQLite.
- Несохранённый текст в других полях, открытый dialog, фокус ввода и любая фаза генерации откладывают component swap. Prompt draft входит в snapshot и сам по себе не блокирует замену. CSS может обновиться, пока JS ждёт.
- Ошибка загрузки или mount нового module откатывается к предыдущему bundle. Ошибка frontend build сохраняет последнюю опубликованную generation; повтор одного и того же bad code hash не выполняется бесконечно.

## Frontend, Core и безопасный restart

| Изменение | Действие |
|---|---|
| `apps/desktop/src/**`, `packages/visual/**` | Frontend HMR; native build и restart EXE/Core не требуются |
| `apps/desktop/src-tauri/**`, `apps/desktop/launch-trust/**` | Targeted desktop build; automatic restart после verified artifact и idle snapshot |
| `crates/**`, кроме `crates/drm-llm/**`; корневые `Cargo.toml`/`Cargo.lock` | Targeted desktop build с path dependencies; automatic restart после verification |
| `crates/drm-llm/**`, `tools/llama-native/**` | Runtime/Shader profile pending; старый worker и EXE не перезапускаются как обновлённые |

Native pipeline:

1. Watcher увеличивает local revision и инвалидирует подготовленный artifact.
2. Build ждёт валидный trusted `ready.json`; SHA, branch и config fingerprint фиксируются до запуска.
3. Cargo собирает только `drmLLMstudio` в debug с `--locked` и session-local target.
4. После build повторно сравниваются native fingerprint и ready SHA. Любое изменение отклоняет artifact.
5. EXE копируется в уникальный `<session>\revisions\build-*`; SHA-256 source/copy сравниваются. В `artifact.json` записываются revision, source SHA, fingerprint и hash. Существующий worker копируется byte-for-byte рядом с EXE и не пересобирается.
6. Только после этого revision становится `restartPrepared`. При свежем idle native lifecycle клиент вызывает `drm-dev-flush`, ждёт animation frame, повторно проверяет generating/drafts/dialog/focus и подтверждает request. Только затем окно вызывает `plugin:window|close`.
7. Supervisor запускает именно verified artifact. Сам по себе `spawn` не очищает revision: она завершается только после первого свежего native lifecycle нового EXE. До handshake last-good не меняется; endpoint и isolated data directories сохраняются для восстановления состояния.
8. Только после успешного handshake A1 публикует native `running.json` с artifact SHA-256. Builder независимо проверяет status и только затем меняет `running_sha`/`last_good_sha`; publication готового worktree сама по себе таким доказательством не является.

При build error предыдущая working version сохраняется. Unexpected exit не очищает pending revision и не вызывает restart loop. Новая правка во время build или close инвалидирует старый artifact. Explicit `restart/block` не приводит к повторному close loop; повтор возможен через `r` после устранения причины. Команда `r` также повторяет failed build или запускает verified artifact после уже завершившегося окна.

Команда `q` останавливает сервер и idle окно. Во время генерации или ввода окно не убивается автоматически — его нужно закрыть вручную после сохранения. При потере сервера клиент продолжает polling и восстанавливает соединение на сохранённом endpoint. Уже открытое нативное окно не дублируется новым EXE.

## Задержка

Сервер записывает `sourceAt` при получении новой ревизии или начале watch-сборки. Клиент после фактического mount/CSS apply отправляет `latencyMs = appliedAt - sourceAt` и `buildMs`. В терминал выводится:

```text
DEV_LATENCY kind=component latency=...ms build=...ms source=...
DEV_LATENCY kind=css latency=...ms build=...ms source=...
```

Последние 20 измерений доступны по напечатанному capability URL с суффиксом `metrics`. Время ожидания из-за ввода или генерации входит в `latencyMs`, поэтому такие измерения нужно интерпретировать отдельно. Синтетические unit-значения не являются доказательством цели 1–2 с; физический Windows/WebView2 замер — **NOT_RUN**.

## Состояние 12 шагов

| Шаг | Реализация | Доказательство |
|---|---|---|
| 1. Нативное Tauri окно | Loopback external URL, debug-only context, isolation guard | Rust/source tests PASS; Windows window **NOT_RUN** |
| 2. React HMR | Hashed dynamic module replacement | Client unit PASS; WebView2 **NOT_RUN** |
| 3. CSS и темы | Отдельный stylesheet + theme snapshot | Client/devState unit PASS |
| 4. Компоненты | Mount/unmount, rollback, bad-hash suppression | Client unit PASS |
| 5. Чат | Prompt snapshot + изолированная SQLite | Snapshot PASS; real chat/restart **NOT_RUN** |
| 6. Панели | Panel/rail snapshot + существующий layout storage | devState unit PASS |
| 7. Активная сессия | Owned `lastSession` restore в native и DEV fixture | TypeScript/build PASS; native restore **NOT_RUN** |
| 8. Frontend/Core | Отдельные esbuild и targeted cargo processes, DEV data roots | Supervisor unit PASS; real cargo **NOT_RUN** |
| 9. Нужен ли restart Core | frontend/shell/core/runtime classifier | Native unit PASS |
| 10. Recovery/restart | Exact endpoint, verified artifact, cooperative close, snapshot | Client/native unit PASS; physical restart **NOT_RUN** |
| 11. Задержка | source-to-apply metrics и build time | Metrics endpoint unit PASS; 1–2 s **NOT_RUN** |
| 12. Инструкция/доказательства | Этот документ, targeted commands и REVIEW в PR | Независимое exact-head review ожидается |

## Адресные проверки

Из корня репозитория:

```powershell
node --test apps/desktop/dev/*.test.mjs
node apps/desktop/node_modules/typescript/bin/tsc -p apps/desktop/tsconfig.json --noEmit
node apps/desktop/node_modules/typescript/bin/tsc -p apps/desktop/dev/tsconfig.json --noEmit
rustc --edition 2021 --test apps/desktop/src-tauri/src/dev_window.rs -o "$env:TEMP\drm-dev-window-tests.exe"
& "$env:TEMP\drm-dev-window-tests.exe"
rustfmt --edition 2021 --config skip_children=true --check apps/desktop/src-tauri/src/dev_window.rs
node --test apps/desktop/tests/*.test.mjs
npm run build --prefix apps/desktop
git diff --check
```

Фактические результаты и времена для exact HEAD фиксируются в PR REVIEW. Native supervisor tests используют mock processes: они доказывают revision/build/restart logic, но не компиляцию Tauri/Core.

**NOT_RUN:** полная и targeted реальная компиляция Tauri/Core, реальное нативное окно Windows 10, WebView2 IPC/HMR, реальная генерация и SQLite restart, Runtime/Shader profile build, физический GPU/Vulkan, цель 1–2 с, полная приёмка, тяжёлый CI и публикация.
