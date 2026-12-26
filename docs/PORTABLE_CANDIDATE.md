# Portable 0.1.7 — инвентарь кандидата

PR #193. Авторитет версии: `apps/desktop/src-tauri/tauri.conf.json`. Не bump до приёмки. Распространение только Portable; индивидуальные in-app обновления файлов, без NSIS или recurring distribution ZIP.

- GGUF metadata: `crates/drm-llm/src/gguf.rs`.
- Chat projection и continuation: `apps/desktop/src/chatPresentation.ts`.
- UI и renderer: `apps/desktop/src/main.tsx`.
- Build cache evidence: `docs/BUILD_CACHE_KNOWLEDGE.md`.

Baseline aa45fea7: Fast 50615757851 и Production 50615757845 passed. Новые изменения требуют свежего CI. Hybrid recurrent memory остаётся неизвестной; не auto-apply conventional KV estimate к hybrid models. Физическая Vulkan приёмка отделена от CI.

## MASTER handoff — 2026-12-20

Source checkpoint: 727b581ec2cff78ec21d46fa99b7fa23eb38e647. Ветка fix/product-quality-vulkan-20261214; main/base 54a8246e9f14c7b99a2fcf0c8b59dcca8b240ec1. PR193 open, Draft, не merged. Этот documentation commit не меняет application sources.

### Реализованные milestones
- Локальный GGUF CPU/Vulkan resident worker, Qwen chat template, streaming, Stop, SQLite history, model selection, in-app Portable update. Физическая device acceptance должна отличаться от CI.
- Компактный workspace, persistent console/status footer, device и VRAM telemetry, collapsible Runtime details (082945f4); measured VRAM только когда существуют valid Vulkan metrics.
- Offline Markdown/TeX subset (568dd47f): fractions, roots, scripts, common symbols; без external renderer dependency. Complex environments не поддерживаются.
- Проверенная conventional attention KV geometry (3534aebb); scalar GGUF metadata exposed через Tauri в UI (fc8b4cbf); conservative context/GPU placement estimate (5bdb2be4), TS syntax fix (ce5f5d91).
- Continuation prompt сохраняет original question, точное suffix/prefix overlap removal в display, raw SQLite unchanged (ad0ef087). Отдельная continuation generation в той же session; semantic dedup не реализован.
- Browser assertions выровнены с footer и collapsed Runtime panel (7d30749b, aa45fea7); Portable documentation обновлена.
- 727b581e: bounded metadata array traversal, live continuation projection, block formula delimiter correction, candidate inventory. MASTER reports — PARTIAL, не полная приёмка.

### Queue и ownership
Protocol #165 и registry #170: READY без valid CLAIM для 300 секунд -> MASTER_TAKEOVER -> MASTER реализует напрямую. Не ждать idle workers или duplicate assignments. Late workers не должны редактировать taken-over tasks. #194–202 уже integrated и closed; #190–192 historical PR164, не replay stale patches.
- #203 takeover comment 7885424377; report 7885431358: bounded GGUF traversal implemented; hybrid memory outstanding.
- #204 takeover 7885424750; report 7885431765: continuation projection integrated; history tests outstanding.
- #205 takeover 7885425197; report 7885432135: formula delimiter fix; renderer tests outstanding.
- #206 takeover 7885425563; report 7885432486: candidate inventory; final organization/acceptance outstanding.
Все четыре reports ссылаются на 727b581e. Не закрывать solely на partial report.

### CI evidence
- aa45fea7: Fast 50615757851 PASS, Production 50615757845 PASS (предыдущий baseline).
- 727b581e: Fast [50616413038](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616413038) SUCCESS, Production [50616413024](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616413024) in_progress при handoff read. Перепроверить текущие результаты; не assume PASS.
- Warm cache baseline 53d0b212: Fast 50611907677 и Production 50611907674 PASS, zero Cargo Compiling/Downloaded в relevant jobs. См. BUILD_CACHE_KNOWLEDGE.md и 36066025. Сохранять exact и compatible caches, content-verified timestamp restoration, pinned dependencies и offline-first поведение. Zero recompilation применяется только к unchanged inputs.

### Следующий агент — порядок приоритета
1. #203: завершить hybrid memory. Прочитать фактические pinned llama.cpp architecture metadata (llama-cpp-sys-2 0.1.161); различать full-attention layers от recurrent layers, KV bytes per token от fixed recurrent state, total weight bytes от active MoE parameters. Не угадывать keys, dimensions или recurrent state layout. Существующий estimate использует file size как weight proxy и dedicated capacity, не free VRAM; unknown hybrid geometry должен disable automatic apply. Учесть graph/buffer overhead и selected device; различать measured от estimated. Добавить bounded parser и hybrid geometry tests. Inspect array skip bounds и поведение на tokenizer arrays.
2. #204: верифицировать live/saved/copy continuation paths, repeated continuations, cancellation, token limit и SQLite reload; тестировать exact overlap без изменения raw history.
3. #205: тестировать streaming Markdown tables, lists, incomplete formulas, currency и code fences; улучшать фактический rendering rather than добавлять dependencies unnecessarily.
4. #206: reconcile version/docs и reports, закрывать только accepted work. Version authority tauri.conf.json; npm 0.0.0 — internal placeholder.
5. Завершить Fast/Production и реальную Portable приёмку. Без NSIS, без extra distribution ZIP; technical updater ZIP и checksum retained. Нет version bump или merge до приёмки.

### Product acceptance и operating constraints
Windows 10, RX 7800 XT 16 GiB, Xeon E5-2678 v3, 64 GiB RAM; target Qwen3.6-35B-A3B-UD-IQ2_M (~10.73 GiB). Предыдущие user settings context 4096, output 512, threads 8, all GPU layers, Auto Vulkan. Проверить real answer, token rate, GPU/VRAM, Stop, history и update; CI alone не может доказать physical GPU PASS. Product First: реализовывать source changes, избегать redundant audits и cache rebuilds. Main unchanged, Draft preserved, CAS expected_sha force=false, без paid resources, preserve existing gates и caches. Перечитать PR HEAD перед writes. Не restart completed work. Нет autonomous background worker execution assumed.

## Release hardening checkpoint — 2026-12-20

Текущие source safety changes: conventional auto-KV estimates disabled для полного `qwen3` family до тех пор пока exact hybrid/recurrent geometry выбранной модели не прочитана из authoritative llama.cpp metadata. Это намеренно conservative: unknown state size не является zero-byte allocation, и GPU placement не применяется автоматически. Bounded GGUF tokenizer-array tests покрывают following scalar metadata и truncated input. Предыдущий коммит `0614a160` Fast [50616763707](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616763707) и Production [50616763706](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50616763706) оба PASS. CI нового коммита должен проверяться отдельно. Реальная Windows/Vulkan приёмка остаётся pending; не заявлять public release или bump version до удовлетворения.

## User acceptance FAIL — visible worker console (2026-12-20)

Пользователь наблюдал чёрную консоль drm-stdio-local-worker.exe поверх desktop GUI. При source 963cbed6 Windows ResidentWorker::spawn lacked CREATE_NO_WINDOW. Hotfix добавляет Windows CommandExt::creation_flags(0x0800_0000) напрямую к существующему spawn перед .spawn(); stdin/stdout pipes, stderr placement log, process lifetime и native worker binary inputs не изменены. Static guard включён в существующий desktop preflight; фактическая Windows visibility, generation, Stop и history всё ещё требуют нового Portable user run. Нет version bump, нет release, нет native/cache/gate changes. Product First 2.0 documented в AGENTS.md и DEVELOPMENT_REGULATION.md; нет manual duplicate CI runs.

## Product First 2.0 — итерация после console hotfix

Baseline e5abc0ea: [Fast 50618926245](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50618926245) Core Windows 71 s, browser 32 s, engineering 4 s; [Production 50618926333](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50618926333) desktop job 203 s (Cargo fetch desktop 22 s, native fetch 3 s, target restore 9 s, integration tests 16 s, executable build 60 s). Exact worker cache HIT; desktop exact EXE MISS, compiler cache 9 hits / 0 misses. Portable artifact 17363307711; real CPU GGUF, streaming, Stop, SQLite reopen, resident warm model reuse PASS в CI. Interactive no-console на Windows 10 и RX 7800 XT Vulkan остаются NOT RUN.

Новый packet: restore exact Desktop EXE перед fetching его Cargo sources/compiled target; skip those только на exact accepted EXE hit. Native build сохраняет свой own locked fetch на worker miss; eliminate unconditional redundant native fetch. Shared archive save происходит после required fetches. Native cache identities и accepted executable key expression unchanged; нет gate или release scope change. Fast остаётся unchanged (71 s baseline, avoid cache invalidation для minor tweaks); нет manual rerun. Фактическое timing improvement требует новых CI evidence.

UI: continue latest saved reply после restart, preserve typed draft, warn on insufficient continuation budget, copy projected reply consistently, retry original question rather than nested continuation prompt, project saved answer в history, avoid treating adjacent dollar currency amounts как inline TeX. Raw SQLite/history и native inference contracts unchanged. Нет version bump, только Portable.

## Primary product goal — one-click differential update (2026-12-20)

Владелец скорректировал приоритет: пользователи не должны скачивать полный архив для каждого изменения. Существующий updater был ZIP-only и GET releases/latest возвращал 404 (нет stable Release). Предыдущие fcfb360 Fast 50620608082 и Production 50620608100 оба PASS. Новый protocol: stable immutable versioned release несёт два EXEs, README и SHA256SUMS.txt со всеми тремя data-file hashes. Сначала read manifest, verify release asset digest, compare фактический installed SHA-256, download только changed files, stage с local copies, verify entire inventory, replace только changed files, self-check и restart/rollback. Legacy ZIP fallback остаётся только для old release compatibility. CI stages individual files, использует unavoidable Actions artifact transport (не nested distribution ZIP), publishes individual assets только под существующим main release scope. Пока нет stable Release; существующие ZIP-only applications требуют one-time bootstrap, и physical update acceptance остаётся pending. Candidate update channel требует explicit release decision; нет Draft/main change или premature publication. Нет version bump до приёмки. Primary acceptance: changed app EXE downloads; unchanged worker neither downloaded nor replaced; user data preserved, restart succeeds.
