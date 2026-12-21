# Lead master: обязательный handoff после adapter v0.1 / release v0.1.10

Статус: adapter v0.1 **влит в main и опубликован** (stable v0.1.10, Latest). Репозиторий `dreamkinRU/drmLLMstudio`. Issue-реестр: [#245](https://github.com/dreamkinRU/drmLLMstudio/issues/245). Владелец разрешил сохранять знания для будущих разработчиков. Этот документ **не предоставляет разрешений на merge, публикацию релиза, изменение main/base или обход gates**; значимые продуктовые и архитектурные решения принимает владелец.

## С чего начать каждый новый сеанс

1. **Фактически** запросить GitHub состояние `main` (HEAD, открытые PR/issues, последние runs). Не полагаться на SHA из диалога. Checkpoint на 2026-12-21: main `e94feee` (merge #243), stable v0.1.10 Latest; новый коммит меняет этот checkpoint.
2. Прочитать [контракт адаптера](../contracts/ADAPTER_CONTRACT.md), [план восстановления](../product/recovery/README.md), [DECISIONS](../core/DECISIONS.md) (уточнение S06-01 от 2026-12-21), [AGENTS.md](../../AGENTS.md), [регламент](DEVELOPMENT_REGULATION.md).
3. Установить фактическую доступность Rust, Node, сети, GitHub Actions. `cargo`/Windows нельзя предполагать; локальные проверки **не доказывают** Windows-поведение, реальную inference или нативную приёмку.
4. Прочитать исходники целевых файлов **до** правок. Записывать исходные SHA, ветку, команды и логи.
5. Не путать `PASS`, `PARTIAL`, `NOT RUN`, `UNAVAILABLE`, `STALE`. На каждой проверке фиксировать SHA, toolchain, runner, run/job/log refs и ограничения.
6. Изменять только согласованную ветку, не main/base; без force; остановка при SHA drift. Merge и релиз — только с явного подтверждения владельца.
7. После подтверждённого этапа обновлять профильные документы со ссылками на фактическое доказательство; следующий агент продолжает с этих файлов, а не с догадок о прошлых чатах.

## Важные технические факты (проверены исходниками и CI)

- **Контракт адаптера v0.1**: `docs/contracts/ADAPTER_CONTRACT.md`. Нормативны §3.3 (интерфейс `CoreAdapter`: readStatus/readHardware/readHistory/readGeneration), §3.5 (модель ошибок), §6 (joint acceptance). Семантика `readHistory` запинана: `limit` = максимум возвращаемых записей (клиентское усечение, `nextCursor` = id последней возвращённой записи), unknown session/cursor → `storage.not_found`; host `read_dialogue_page` отдаёт фиксированную страницу 20.
- **DTO**: `crates/drm-contracts/src/dto.rs` (StatusResult, GpuInfo, HardwarePassport, HistoryRecord, HistoryPage). TS — `packages/contracts/enums.generated.ts`, **генерируемый файл, ручные правки запрещены**; регенерация: `cargo run -p drm-contracts --bin export-ts`, проверка parity diff.
- **Wire**: `state` = enum `GenerationState`; `persistedSeq` = canonical uint64 decimal **строка**. Tauri-команды возвращают контрактные DTO; маппинг `drm-composition::history_record_dto`.
- **Visual adapters**: `packages/visual/adapter.ts` (интерфейс), `packages/visual/adapter-fixture.ts` (browser fixture, данные помечены), `apps/desktop/src/adapters/tauri-adapter.ts` + `index.ts` (singleton). **Единственная граница импорта `@tauri-apps/api` — `apps/desktop/src/adapters/**`**; `packages/**` никогда не импортирует Tauri; package→app импорты запрещены. Guard: `scripts/check-no-tauri-imports.mjs` (детектирует реальные импорты; ALLOWLIST сейчас: `main.tsx`, `localStream.ts`, `platform/diagnostics.ts`; `--strict` после #235).
- **Joint acceptance**: `apps/desktop/tests/adapter-joint/` (entry.ts, mock-tauri.mjs с реальной host-семантикой, run.mjs). Запуск: `node apps/desktop/tests/adapter-joint/run.mjs` (нужен `npm ci` в apps/desktop). Эталон: 7/7 сценариев идентичны Tauri-vs-fixture; подключён к CI Fast/browser.
- **S06-01 (вариант B, подтверждён владельцем)**: каждый процесс имеет одного владельца в своём домене. Локальный CPU-режим — процессы host-owned (LocalInference/ResidentWorker), Core только персистентность; protected — Core-owned (WorkerSupervisor). `Host::stop`: `stop_all()` **до** `Core::shutdown()`, порядок менять запрещено. Регресс-тест `local_chat_does_not_register_processes_in_core` (cfg(windows), Core/Windows CI). Пересмотр единого владельца — на G4.
- **Release mechanics**: версия только в `apps/desktop/src-tauri/tauri.conf.json` (строка 3). Publish job на push main создаёт `v<version>` + latest, если релиза ещё нет; иначе «Version already published». `publish_preview` зашит на PR #220 (legacy). **Credential агента не может создавать релизы** («Creating GitHub releases is not allowed») и не может re-run workflows (actions read-only) — релизы публикует владелец через UI либо CI.
- **Toolchains**: Fast/core-candidate пиннен на Rust **1.85.0**; desktop-candidate использует **1.100.1**; TypeScript **5.8.3**, `moduleResolution: "Bundler"` (импорты generated DTO — без расширения `.ts`).
- **Pre-existing, не путать с регрессиями**: (а) clippy 1.100.1 флагает duplicated attribute `drm-llm/pipe_transport.rs:277-278`, пиннед 1.85.0 — нет; (б) [#244](https://github.com/dreamkinRU/drmLLMstudio/issues/244) — рассинхрон валидации модели хост/worker существовал и в v0.1.9 (diff merge по этим файлам пустой).

## Открытые поручения (приоритет)

1. **#244 — баг валидации моделей (высокий, user-facing)**: хост принимает Ollama-блобы `sha256-<64hex>` (`local_inference.rs:219`), worker требует `.gguf` (`tools/llama-native/src/local_resident.rs:14-21`) → `model_load_failed: invalid resident worker layout`. Найден на приёмке v0.1.10. Фикс: единый авторитет валидации (хост режет blob-имена заранее ИЛИ worker принимает правила хоста) — значимое решение, сначала варианты владельцу. Ориентир: патч v0.1.11. Оговорка: ту же ошибку дают другие условия layout (cwd=`rw`, canary) — сверить env worker'а.
2. **#235 — декомпозиция `main.tsx`** (контракт §4): main.tsx < 200 строк, ноль `invoke(`; hooks `useChat.ts`/`useSessions.ts`; после миграции удалить `platform/diagnostics.ts`, сократить ALLOWLIST, CI на `--strict`. `localStream.ts` — осознанное исключение до v0.2.
3. **#242 — structured host errors (v0.1.1)**: host-wire `Result<T,String>` не несёт доменные коды (Tauri-путь оборачивает всё в `transport.ipc_failed`, fixture выдаёт `storage.not_found`). Нужны serde-ошибки host-команд; **осторожно с catch-обработчиками в main.tsx** (связано с #235).
4. **Deferred v0.2+**: stream subscription (blocked CHAT-01), generate через Core (CHAT-06/G2 trust), settings, model registration via Core.

## Кто выполняет что

- **Lead master**: держит очередь, назначает задачи, требует доказательства, эскалирует значимые решения владельцу; не merge/reлейзит без подтверждения.
- **Архитектор контракта**: владеет `ADAPTER_CONTRACT.md` и generated DTO; независимо верифицирует PR воркеров (tsc strict, runtime smoke, boundary, joint harness).
- **Core/Visual/Platform воркеры**: реализуют задачи по issue с точными путями и scope limits; draft PR; правки по ревью fast-forward.
- **Владелец**: продуктовые и архитектурные решения, sign-off §8, merge, релизы, приёмка.

## Обязательные запреты

Не merge/reлейзить без явного подтверждения владельца; не создавать релизы агентским credential (технически запрещено); не редактировать `enums.generated.ts` вручную; не переписывать историю append-only документов (DECISIONS.md, ROADMAP); не ослаблять security gates и guard-скрипт ради упрощения; не рефакторить `local_inference.rs`/`resident_worker.rs` вне границы S06-01; не выдавать локальные Python/source-проверки за native/Windows-приёмку; не путать pre-existing дефекты (#244, clippy 1.100.1) с регрессиями своих изменений.

## Проверочный набор команд

```sh
cargo +1.85.0 build --workspace --locked
cargo +1.85.0 test --workspace --locked
cargo +1.85.0 clippy --workspace --locked --all-targets -- -D warnings
cargo +1.85.0 fmt --all -- --check
python scripts/check_core_architecture.py
cargo +1.85.0 run --quiet --locked -p drm-contracts --bin export-ts > /tmp/enums.ts && diff /tmp/enums.ts packages/contracts/enums.generated.ts
cd apps/desktop && npm ci && npx tsc --strict --noEmit && npm run build
node scripts/check-no-tauri-imports.mjs
node apps/desktop/tests/adapter-joint/run.mjs
```

Desktop Tauri build в Linux-sandbox недоступен (glib/MSVC) — покрывается CI desktop (Windows). cfg(windows)-тесты исполняются только в Core/Windows CI; компилируемость тела проверяется на Linux временным снятием cfg с последующим восстановлением.

## Checkpoint 2026-12-21

- main `e94feee` (merge #243); предыдущий `63f4a9c` (merge #241, adapter stack). Stable **v0.1.10 Latest** ([release](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.10)); v0.1.9 более не latest.
- CI: [Production run 50834494951](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50834494951) и Fast run 50834494840 на `e94feee` — success; publish создал v0.1.10. На PR #243 ([run 50828960609](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50828960609)) Core/Windows, browser (включая joint acceptance), desktop, engineering — pass; Windows-тест S06-01 `local_chat_does_not_register_processes_in_core ... ok` ([job 156852238711](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50823594376/job/156852238711)).
- Приёмка владельца v0.1.10: приложение запускается, Core ready, аппаратный паспорт читается, updater отказывает в downgrade; генерация падает на Ollama-blob модели → #244 (pre-existing).
- Закрыто: PR #231/#238/#239/#240/#241/#243; issues #232/#233/#234/#236/#237. Открыто: #244, #242, #235; handoff-реестр #245.
