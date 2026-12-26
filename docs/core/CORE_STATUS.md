# CORE-01–08 — отчёт о выполнении и остаточные gates

[prepatch #1 / PR #3](https://github.com/dreamkinRU/drmLLMstudio/pull/3). Владелец запросил все CORE-шаги и разрешил нужные PR без ожидания ревью. Продолжено в существующем PR, а не дроблением workspace. Все восемь областей имеют кандидатов реализации; **не приняты**. Не предполагается закрытие G0 или авторизация merge. Нет выполнения недоверенных моделей.

| Задача | Источник / доказательство | Область кандидата | Остаток |
|---|---|---|---|
| CORE-01 | [отчёт](CORE_01.md) | std-only bootstrap/runtime | Rust build и native приёмка |
| CORE-02 | [отчёт](CORE_02.md) | DTO subset, serde, enum/state/sequence, ts-rs export | полный инвентарь операций, типизированные результаты, канонический fingerprint, фактически сгенерированный TS |
| CORE-03 | [отчёт](CORE_03.md) | SQLite worker, schema, durable prompt/checkpoint, резервирование операций | полная доменная schema/read/restore, интеграция durable effect, migration/backup/fault тесты |
| CORE-04 | [отчёт](CORE_04.md) | типизированный composition root, явная активация | end-to-end интеграция scheduler/policy, architecture fitness |
| CORE-05 | [отчёт](CORE_05.md) | deny default, grants/challenge/revocation | аутентифицированный IPC, durable dedup, OS vault, brokers, policy/native тесты |
| CORE-06 | [отчёт](CORE_06.md) | CPU/RAM/disks/OS, Windows DXGI | NVML, точный GPU/driver/PCIe, native hardware evidence |
| CORE-07 | [отчёт](CORE_07.md) | атомарные логические резервирования RAM/GPU | измеренный admission и reconciliation, фактический OOM/pressure |
| CORE-08 | [отчёт](CORE_08.md) | supervision дочерних процессов, timeouts/cancel directive/kill/reap | проверенный запуск, IPC, Job/AppContainer, descendants и native proof |

## Build evidence

Локальное окружение: Rust/Cargo отсутствует (проверены пути команд и файловая система), поэтому локальные Rust compile/test/fmt/clippy NOT RUN. Добавлен отдельный candidate workflow в этом PR, read-only permissions, hosted Linux/Windows, без секретов, точный checkout SHA, candidate Rust 1.85.0, генерация lock при отсутствии, фактические build/test/CLI/export и TypeScript check, clippy/fmt. Результат workflow не заявляется до наблюдения. Cargo.lock удалён, потому что старый lock был невалиден после добавления внешних зависимостей; workflow логирует реально сгенерированный lock для ревью, затем точный resolved lock коммитится отдельно. Не обязательная branch check до отдельной настройки; нет изменений защиты main. GitHub-hosted Windows не является доказательством совместимости owner GPU/AppContainer/MXC. Предлагаемые прямые пины: serde 1.0.219, serde_json 1.0.140, ts-rs 10.1.0, rusqlite 0.37.0 bundled, sysinfo 0.33.1, windows 0.58.0; TypeScript 5.8.3 только для compatibility test. Это кандидаты совместимости, не одобренный supply chain или аудит уязвимостей.

## Область текущего кандидата

Отдельные crates только для фактических ответственностей: drm-runtime, drm-contracts, drm-storage, drm-policy, drm-resources, drm-platform, drm-composition. Существующие Visual/Design файлы не изменены. Нет engine workers/inference, нет production deployment. Startup/progress/confirmation/queue/resource limits предварительны. Готовность Core заблокирована до фактической сборки, недостающей функциональной работы и применимой независимой приёмки; нет фабрикованных PASS или обхода gates.

## Первая фактическая hosted сборка

[Ubuntu push job 147966132349](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48204879322/job/147966132349), коммит `0c19f71123de0a4ae002e003ddafb225cc2de164`: dependency resolution PASS, workspace check PASS, 51 passed / 0 failed / 1 ignored child-only fixture, runtime smoke PASS, TS exporter и syntax type-check PASS. Однако ts-rs проигнорировал комбинированный атрибут tag/content/deny_unknown_fields, поэтому DTO wire parity ещё не доказана. Clippy FAIL (nonminimal_bool) и formatting FAIL. Применён фактический rustfmt diff только после проверки каждого source hunk; исправлено reported Clippy expression; разделены serde attributes и добавлен typed TS compatibility fixture. Cargo.lock взят verbatim из фактической генерации runner, не угадан. Требуется rerun. Независимое одобрение и native owner GPU проверки остаются OPEN.

## Persistence and policy follow-up

Добавлены точные scoped grants, policy-instance-bound boxed one-use authorization (также адресует наблюдаемый Clippy large enum), challenge cancellation, bounded generation reads и on-disk reopen tests; local create-session operation effect и replay record разделяют одну транзакцию. Закоммичен фактически сгенерированный TypeScript из второго Ubuntu CI job после прохождения его compatibility fixture. Добавлена dependency graph/unsafe-boundary architecture fitness check. Новые изменения требуют rerun; исторический CI на `6ed973d` прошёл build/tests/TS/fmt на Ubuntu, Clippy упал на large Decision variant. Windows на первой ревизии прошёл build/tests/TS до lint/format failures. Strict serde unknown-field warning — ограничение генератора, Rust deserialization сохраняет deny_unknown_fields и TS fixture проверяет поддерживаемую wire shape. Нет заявления OS trust или независимой приёмки.

## Третий hosted run

[Ubuntu job 147969061443](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48205736917/job/147969061443) для `1552a71c3a855f38cacbf9a1659467a34d24b0ad`: architecture check, build, 56 passed / 0 failed / 1 ignored fixture, smoke и generated TS compatibility, Clippy PASS; formatting reported 23 hunks. Применены все проверенные runner rustfmt hunks (без source semantic edits в formatting follow-up). Финальная ревизия должна быть перепроверена; независимое одобрение не предполагается.

Composition follow-up соединяет фактические Policy + Storage для доверенного локального создания сессии с подтверждением и durable replay, историческими generation reads, read-only status/hardware. Добавлены session DTOs, два теста и явное отклонение преждевременного inference. Прямая локальная path dependency на drm-contracts отражена в Cargo.lock workspace package entry только (registry hashes не изменены); проверьте locked build. Сгенерированный TS требует регенерации из CI; нет ручного TS claim.

## Hosted verification и integrated slice

[Run 48205927916](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48205927916) для `89e546161c723786703280b8f87554f47ac61c2f`: Linux и Windows все steps PASS, включая architecture fitness, check, tests, smoke, generated TS parity, Clippy, rustfmt. [Ubuntu job 147971152245](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48206364104/job/147971152245) для integrated follow-up `fe1937c`: build, 58 passed / 0 failed / 1 ignored fixture, smoke, Clippy PASS. TS generation/typecheck завершён, но tracked binding diff вызвал export step FAIL; rustfmt reported 11 hunks. Применены все проверенные runner hunks и точный emitted TS; фактически напечатанный Cargo.lock совпадает с закоммиченным lock byte-for-byte. Добавлен TS session creation fixture. Требуется финальная перепроверка. Нет независимой приёмки или фактического owner GPU/LLM/isolation proof.

## Локальная верификация G1 code evidence (2026-12-09, коммит 8e978ae)

Sandbox Rust 1.100.0 stable x86_64-unknown-linux-gnu, offline-locked workspace: `cargo build --workspace --locked` PASS; `cargo test --workspace --locked` 80 passed / 0 failed / 1 ignored across 25 suites; `cargo clippy --workspace --locked --all-targets -- -D warnings` PASS (только известная ts-rs generator note на `deny_unknown_fields`; serde runtime strictness сохранена); `cargo fmt --all -- --check` PASS; `scripts/check_core_architecture.py` PASS (8 crates, точный разрешённый dependency graph, нет циклов, `#![forbid(unsafe_code)]` везде кроме drm-platform dxgi); `cargo run -p drm-contracts --bin export-ts` output byte-identical к checked-in `packages/contracts/enums.generated.ts`; `tsc --strict --noEmit` (TypeScript 5.8.3) на `packages/contracts/compatibility.fixture.ts` PASS. Hosted main CI на 8e978ae (2026-12-09 04:32 UTC): Core candidate checks, Windows desktop candidate, Windows native llama candidate, Sandbox compatibility and native fixture, Shared CI environment — все success. G1 code-level evidence PASS; формальное закрытие gate всё ещё требует независимой приёмки и не заявляется.

## G3 groundwork: durable session history (2026-12-09, локально, Rust 1.100.0)

Добавлен `sessions.read_history` end to end: `ReadHistoryParams`/`HistoryEntry` DTOs + `Command::ReadHistory` в drm-contracts (TS export регенерирован, fixture расширен, tsc strict PASS, export parity byte-identical); `Action::ReadHistory` scope/validation в drm-policy (deny-default, session-scoped, limit 1..=1024); `StorageWorker::query_history` + bounded `read_history` в drm-storage (сессия должна существовать, insertion order, persisted_seq/bytes limits перепроверены, 2 новых теста включая worker roundtrip и bounds). Workspace: 87 passed / 0 failed, clippy -D warnings PASS, rustfmt PASS, architecture check PASS. Нет schema migration (читает существующую generations table); нет inference или UI claims.

## G3 groundwork: stream tracker + history через composition (2026-12-09, локально, Rust 1.100.0)

T-STREAM: новый `drm_contracts::stream::StreamTracker` — per-generation epoch-bound watermark; append/duplicate/resync classification через `classify_delta`, epoch change forces resync reset, terminal states lock the stream (3 теста). G3 wiring: `Command::ReadHistory` теперь течёт через `Core::submit` (policy allow/deny + `CoreResult::History`) в `StorageWorker::query_history`; composition test покрывает deny для других callers/scopes и empty-history allow. Workspace: 101 passed / 0 failed, clippy -D warnings PASS, rustfmt PASS, architecture check PASS. Replay authorization и фактический UI streaming остаются открытыми (CHAT-01/CHAT-06).
