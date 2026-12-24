# Lead master: обязательный handoff после adapter v0.1 / release v0.1.10

> **АКТУАЛЬНЫЙ CHECKPOINT — 2026-12-24 18:15 UTC.** Этот раздел supersedes все более старые статус-строки и checkpoint’ы ниже. Ниже сохранена история; она не подтверждает текущие SHA, releases, Issues или настройки GitHub.

## Checkpoint 2026-12-24 (актуальный)

**Фактическое состояние, проверенное через GitHub readback:**

- **Main:** `ca2afc07432c96cba86f02e76b94e4aff140512a`. **Stable:** [v0.1.18](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.18), target `b9e752160bf4fb784482c0ff607b451ec7c1312b`. Main отличается от Stable target только documentation-only PR #322.
- **CI текущего main:** [Fast 51620751126](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51620751126) и [CodeQL 51620750208](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51620750208) — **SUCCESS**. Production для documentation-only push — **NOT APPLICABLE** по path filter.
- **Product/release PR:** [#318](https://github.com/dreamkinRU/drmLLMstudio/pull/318), **draft**, head `9266ae1476ddd3946265cc57a4f05fc2bb490971`. Notes v0.1.17 исправлены в существующей ветке; изменён один Markdown-файл. [Fast 51640454986](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51640454986), [Production 51640454973](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51640454973), [CodeQL 51640446810](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51640446810) — **SUCCESS**. Merge не разрешён этим checkpoint’ом. Документационные checkpoint PR отслеживаются отдельно и не являются release candidates.
- **Открытые Issues — ровно четыре:** #223 (единая доска), #159 (R1 BLOCKED), #6 (оставшиеся CI acceptance), #2 (Visual umbrella). [#189](https://github.com/dreamkinRU/drmLLMstudio/issues/189) закрыт **COMPLETED**, [#25](https://github.com/dreamkinRU/drmLLMstudio/issues/25) — **NOT PLANNED / SUPERSEDED** по явному решению владельца. Открытых `agent:ready` — **0**.
- **Product acceptance:** v0.1.18 принят для local-only Windows Portable scope. Это не protected-inference, R1 или полный Visual sign-off.

**Текущий процесс и границы:**

1. Hybrid Studio **Phase 1 ACTIVE manually**: Owner → PM → Developer → QA → Owner. Старая MASTER/WORKER-модель и фоновые исполнители не создаются; Phase 2 остаётся deferred до отдельного approved plan и инфраструктурного/credential/ruleset решения.
2. До edits нужна approved task card с exact base SHA, paths, exclusions, acceptance и rollback. Публикация — только в свою `vibe/` ветку и draft PR; merge требует отдельного явного owner decision после ревью актуального head.
3. Закрытия #189/#25 — индивидуальные решения владельца, не прецедент для bulk-triage. #159/#6/#2 нельзя закрывать по локальному product PASS, cache HIT или browser fixture.
4. Admin/ruleset readback в этом checkpoint не выполнялся. Старые утверждения о protection, required checks и credential limits ниже считывать как историю; фактическое право проверять конкретной операцией, без обходов.
5. Следующий release требует отдельного PR с version bump и notes, применимого CI, owner acceptance и явного merge/publish permission. Documentation-only merge не должен запускать Stable publish.

**С чего начать следующий сеанс:**

1. Запросить живые `main`, open PR/Issues, `agent:ready` и runs; не полагаться на SHA из старого диалога.
2. Прочитать актуальный блок [ROADMAP.md](../../ROADMAP.md), этот checkpoint, [AGENTS.md](../../AGENTS.md) и [DEVELOPMENT_REGULATION.md](DEVELOPMENT_REGULATION.md); исторические разделы использовать только как контекст.
3. Сверить approved task card и пересечения путей с открытыми PR до первого edit. Сохранять чужие ветки, историю и незавершённые gates.
4. Фиксировать exact SHA, команды, run/job/log и честные `PASS/FAIL/NOT RUN/UNAVAILABLE/PARTIAL/NOT APPLICABLE/STALE`. Не выдавать агентское ревью за независимое человеческое.

---

**История ниже сохранена без переписывания.**

Статус: adapter v0.1 **влит в main и опубликован** (stable v0.1.10, Latest). Репозиторий `dreamkinRU/drmLLMstudio`. Issue-реестр: [#245](https://github.com/dreamkinRU/drmLLMstudio/issues/245). Владелец разрешил сохранять знания для будущих разработчиков. Этот документ **не предоставляет разрешений на merge, публикацию релиза, изменение main/base или обход gates**; значимые продуктовые и архитектурные решения принимает владелец.

> **ИСТОРИЧЕСКИЙ CHECKPOINT — 2026-12-23** (supersedes checkpoint 2026-12-21 ниже; история сохранена). Реестр #245 закрыт в триаже 2026-12-23; живой план — [ROADMAP.md](../../ROADMAP.md). Актуальное состояние теперь находится в checkpoint 2026-12-24 выше.

## Checkpoint 2026-12-23 (исторический)

**Фактическое состояние (проверено через GitHub API в конце сессии):**
- main @ `4178eef` (`ci: publish release notes from versioned file… #298`); открытых PR **нет**; стабильный релиз **v0.1.14 Latest** ([release](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.14), notes обновлены владельцем в UI).
- **В main без релиза:** native-фиксы #291 (Qwen3 thinking recovery в Auto stream, `f771c42`) и #292 (fixture admission gate, `d36f87e`) — кандидат на **v0.1.15**; worker.exe при релизе изменится.
- **Открытые issues (6):** #159 (R1/protected inference — осознанно вне scope 0.x), #6 (CI shared build environment), #2 (Visual spec handoff PM), #223/#189 (процессные решения владельца), #25 (epic Local-first Engineering Runtime — на решение владельца). #289 и #259 **закрыты как accepted 2026-12-23** после физической приёмки владельца ([evidence packet](https://github.com/dreamkinRU/drmLLMstudio/issues/289#issuecomment-7990299524)).

**Конвенции и flow, установленные в сессии 2026-12-22/23 (обязательны к исполнению):**
1. **Ruleset `main` 30260524:** 4 обязательных чека — `Core / Windows`, `browser`, `engineering`, `desktop`; `required_linear_history` → merge только **squash**; bypass-актор — владелец (User 12631738).
2. **Production (`desktop-candidate.yml`) с #297 (`fba688d`) не имеет path-фильтра на `pull_request`** — каждый PR получает чек `desktop` автоматически, ручной `workflow_dispatch` не нужен. **Push-фильтр сохранён** — docs-пуши в main не запускают Production. Publish job: только push в main, защищён проверкой существования версии («Version already published») — **merge PR с бампом версии = автоматическая публикация релиза как Latest**; поэтому финальное «да» владельца требуется ДО merge.
3. **Release notes с #298 (`4178eef`):** описание релиза берётся из `docs/releases/vX.Y.Z.md`, если файл есть (конвенция: [docs/releases/README.md](../releases/README.md)); changelog-файл добавляется **в том же PR, что и бамп версии**; fallback на шаблонный текст сохранён.
4. **Release flow (отработан на v0.1.13/v0.1.14):** ветка `vibe/<slug>-89f044` → PR с бампом `apps/desktop/src-tauri/tauri.conf.json` (единственный файл версии) + `docs/releases/vX.Y.Z.md` → зелёные 4 чека → явное «да» владельца → squash-merge → CI публикует. Проверка после: `gh release view vX.Y.Z`, сверка digest'ей assets с `SHA256SUMS.txt`.
5. **Ограничения credential сессии (проверены отказами):** Actions **read-only** — `workflow_dispatch` запрещён (HTTP 403), ручные запуски workflow делает владелец в UI; правка релизов через API запрещена средой («Editing GitHub releases is not allowed») — notes правит владелец в UI либо они публикуются из `docs/releases/`; connector `update_pull_request_branch` запрещён — обновление ветки делается **локальным merge origin/main в ветку + push** (без force); connector не имеет Actions-инструментов вообще.
6. **Обновление веток PR:** локальный `git merge origin/main` + push (fast-forward, без переписывания истории). При merge main, содержащем те же изменения, что и ветка (например, #292 внутри #291), diff ветки схлопывается автоматически.
7. **Физическая приёмка native-фиксов — протокол из #289:** модель идентифицировать хешем (`certutil -hashfile … SHA256`) и дампом header (PowerShell, окно 64 МБ: `general.architecture`, `tokenizer.chat_template` с `<think>`/`</think>` — шаблон может лежать на offset ~9 МБ, за словарём токенов); бинарь под тестом верифицировать хешем worker'а (сверять с артефактом CI); smoke на реальном железе (Auto+Fast, Stop, телеметрия статус-бара); при невоспроизведении бага — явный owner acceptance остаточного риска. **Внимание:** in-app updater при запуске CI-артефакта предлагает «Обновить до vX.Y.Z» — это откат на релизную сборку (хеши отличаются), не нажимать; артефакты Actions имеют срок хранения (у run 51292781438 — до 2027-01-06), скачиваются со страницы рана → Artifacts.
8. **Триаж 2026-12-23:** закрыты 16 устаревших issues (#224, #260, #245, #76–#101, #150, #165, #170) с комментариями; новые закрытия — только по решению владельца.

**Проверочный набор команд и технические факты из checkpoint 2026-12-21 ниже сохраняют силу**, за исключением явно устаревшего: stable v0.1.10 → **v0.1.14**; main `e94feee` → **`4178eef`**; открытые поручения #244/#235/#242 — **закрыты** (их нет среди открытых issues); реестр #245 — **закрыт**, живой план — ROADMAP.md. Toolchain-пиннинги (Rust 1.85.0 Fast / 1.100.1 desktop) на 2026-12-23 не перепроверялись — сверять с `.github/workflows/` перед использованием.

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
