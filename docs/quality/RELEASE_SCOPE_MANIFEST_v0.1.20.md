# Release Scope Manifest — v0.1.20

- **Дата:** 2026-12-26
- **Владелец:** dreamkinRU
- **Candidate base:** `68eddb547649b917805765dbf936a5e6ba11c54a`
- **Статус:** **HOLD / NOT READY FOR PUBLISH** — подготовка без публикации; Stable `v0.1.20` отсутствует, `stable-publish: hold` сохранён. Exact release Head и digests артефактов фиксируются в release PR и CI, а не самоссылающимся SHA внутри этого файла.

---

## 1. Release ID

- **Версия:** `v0.1.20`; `apps/desktop/src-tauri/tauri.conf.json` содержит `0.1.20`.
- **Тип:** Windows Portable individual files с отдельным optional `drmSkinStudio.zip` в текущем workflow; итоговый asset contract требует подтверждения владельца (раздел 5).
- **Платформа:** Windows 10/11 x64. Owner-recorded hardware evidence: Windows 10 x64, WebView2, RX 7800 XT; другая hardware matrix не заявляется.
- **Предыдущий Stable:** [`v0.1.19`](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.19), tag commit `b87a43b6d632b7bd584af095e19476390c153c00`.
- **Сравнение:** `v0.1.19..68eddb5` — 342 файла, `+5705/-11726`; значительная часть удалений относится к cleanup orchestrator-era tools.
- **License:** Apache-2.0 (`LICENSE`).
- **Scope:** local-only Windows Portable, GGUF inference CPU/Vulkan; protected inference вне scope.

## 2. Включено в scope (Included Capabilities)

| Capability | Статус | Evidence |
|------------|--------|----------|
| Локальный GGUF chat CPU/Vulkan, Stop и SQLite history | ✅ В scope | Исторический [Production 51963958123](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51963958123): native integration 25/25 и GGUF/Stop/SQLite acceptance PASS. Новые discovery/inference changes имеют отдельные full routes на final Head `fbb7292` (ниже). Exact release Head требует applicable evidence. |
| Skin Studio: 4 профиля, сохранённые версии, DnD, read-only Rule Editor, русская локализация и keyboard-accessible FilePicker | ✅ В scope | PR [#348](https://github.com/dreamkinRU/drmLLMstudio/pull/348), [#351](https://github.com/dreamkinRU/drmLLMstudio/pull/351), [#353](https://github.com/dreamkinRU/drmLLMstudio/pull/353); 60/60 browser checks. Owner-recorded 13/13 physical scenarios в [#365](https://github.com/dreamkinRU/drmLLMstudio/pull/365); mapping на exact Stable artifact — PARTIAL. |
| Performance Inspector: worker TTFT/prefill/decode, tokens/s, generated tokens, device VRAM и Core RAM; warnings VRAM ≥90% и TTFT >5000 ms | ✅ В scope | PR [#349](https://github.com/dreamkinRU/drmLLMstudio/pull/349) и [#352](https://github.com/dreamkinRU/drmLLMstudio/pull/352). Unknown значения остаются `null`/`—`; warnings не являются release gates. |
| Authenticated read-only Loopback `GET /api/performance` на `127.0.0.1` | ✅ В scope | PR [#349](https://github.com/dreamkinRU/drmLLMstudio/pull/349): token + Host/Origin + Core grant, deny-default `ReadPerformance`; inference/write routes не добавлены. Loopback tests 7/7 записаны в `SPRINT_ACCEPTANCE_2026-12-26.md`. |
| Offline model discovery и GGUF identity | ✅ Ограниченный G4-lite package | PR [#372](https://github.com/dreamkinRU/drmLLMstudio/pull/372), merge `05d784a`: read-only scan известных Ollama/HF/LM Studio roots, manual registration с полным SHA-256 и repeat identity check перед worker generation. Network, automount, копирование и загрузка при discovery не используются. Physical discovery/mutation и protected TOCTOU closure — NOT RUN. |
| Hermetic native plan и static Runtime/Shader inspection | ✅ Integrity/static only | PR [#355](https://github.com/dreamkinRU/drmLLMstudio/pull/355), merge `72487c2`: versioned dry-run plan, static PE imports/local DLL closure и raw-SPIR-V/pack checks; 19/19 synthetic tests. Real Windows compile, XPRESS decode, loader execution и Vulkan — NOT RUN; exact tool pins incomplete. |
| Differential updater: authoritative downloaded file names/bytes, modular channel preservation и SQLite acceptance helpers | 🟡 PARTIAL | PR [#329](https://github.com/dreamkinRU/drmLLMstudio/pull/329), [#333](https://github.com/dreamkinRU/drmLLMstudio/pull/333), [#334](https://github.com/dreamkinRU/drmLLMstudio/pull/334), [#352](https://github.com/dreamkinRU/drmLLMstudio/pull/352). Modular network acceptance PASS в [run 51899322924](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51899322924); Stable real-network path — NOT RUN. Actual package `verify-release` compatibility — BLOCKING (раздел 5). |
| Modular `preview-modular-*` channel и recovery без Stable fallback | ✅ В коде; отдельный от Stable asset contract | PR [#329](https://github.com/dreamkinRU/drmLLMstudio/pull/329) и modular acceptance run выше. Existing preview содержит 13 assets; его нельзя выдавать за non-modular Stable package. |
| CI cache validation, cleanup orchestrator-era tools/workflows, русская документация и release manifest | ✅ Engineering scope | Issue [#338](https://github.com/dreamkinRU/drmLLMstudio/issues/338), PR [#335](https://github.com/dreamkinRU/drmLLMstudio/pull/335)–[#340](https://github.com/dreamkinRU/drmLLMstudio/pull/340), [#347](https://github.com/dreamkinRU/drmLLMstudio/pull/347)–[#371](https://github.com/dreamkinRU/drmLLMstudio/pull/371). |

### REQ / task / case traceability

| Capability | REQ IDs | Task / case IDs и граница |
|------------|---------|---------------------------|
| Локальный GGUF chat, Stop, SQLite | REQ-007, REQ-010, REQ-047 | CORE-03, LLM-04, CHAT-06; T-WORKER/T-DB/T-CHAT. Полный protected G2/G3 не заявляется. |
| Skin Studio и Rule Editor | REQ-027, REQ-028, REQ-029 | VIS-BASE, VIS-INT-01, PREP-04; T-UI/T-OP. VIS-FULL и редактирование правил остаются deferred. |
| Performance Inspector | REQ-020, REQ-021, REQ-025 | CORE-06, OPT-03, REF-BASE/LLM-05/OPT-01; применимый T-PERF subset. Полный G5 measured suite не закрыт. |
| Loopback performance API | REQ-028, REQ-030 | CORE-05, PLAT-01; T-OP/T-ISO applicable read-only subset. |
| Offline discovery и GGUF identity | REQ-015, REQ-016 | LLM-03, MOD-01; T-MODEL applicable local identity subset. REQ-017 catalog/resumable download исключён. |
| Native Runtime/Shader contract | REQ-006, REQ-036 | TRUST-01, ENG-03, QA-01/QA-03; только integrity/static evidence, не закрытие trust/native gates. |
| Differential updater и release | REQ-034, REQ-043 | CORE-03, REL-01, PREP-05, QA-01/QA-03; T-DB/T-REC/T-CI/T-REL applicable subset. Полный REL-01 G6 не заявляется. |
| CI/docs и protected PR process | REQ-036, REQ-040, REQ-041 | PREP-04, QA-01/QA-03; T-CI. |

## 3. Исключено из scope и known limitations

| Capability | Причина | Условие возврата |
|------------|---------|------------------|
| Protected inference AppContainer/DRMF, R1 SEC-01/TRUST-01 | [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) остаётся BLOCKED и вне local-only scope | Отдельное расширение scope и закрытие mandatory native gates |
| Полный G4–G6, universal catalog/resumable download, cross-engine, plugins и drmRecovery | Deferred для partial 0.x; REQ-017/MOD-02/MOD-03 не закрыты discovery package | Отдельные owner-approved G4–G6 packages |
| Редактирование пользовательских правил в Rule Editor | Сейчас read-only registry/findings viewer | Rule Editor 2.0 как отдельная product task |
| Hermetic Windows native compile, independent shader decode, loader execution и Vulkan | Contract merged, но execution gates [#354](https://github.com/dreamkinRU/drmLLMstudio/issues/354) не закрыты | Owner-approved exact tool pins и native acceptance |
| Benchmark Lab и Resource Simulator | Нет pinned measured baseline/calibration | Отдельные measured/accepted tasks |
| Автоматическая загрузка Skin Studio assets через Portable updater | Skin ZIP и checksum вне `PortableNames` | Только явное изменение updater contract с новыми tests |

Known limitations:

- Discovery read-only и ограничен известными roots/limits; повторный SHA-256 уменьшает, но не устраняет path TOCTOU и не является protected trust proof. Physical discovery/mutation на RX 7800 XT — NOT RUN.
- Native contract выдаёт `PLAN_ONLY_NOT_RUN`, `INSPECTION_ONLY_NOT_EXECUTED` и `CANDIDATE_UNVERIFIED`; static metadata match не доказывает decode/loader/Vulkan compatibility.
- Performance warnings не блокируют generation и не закрывают G5; неизвестные метрики не заменяются оценками.
- Owner-recorded physical PASS не привязан к exact Stable artifact: referenced `docs/quality/PHYSICAL_ACCEPTANCE_WIN10.ps1` отсутствует в `main`.
- Stable real-network update/restart/idempotence/rollback/SQLite preservation — NOT RUN; modular acceptance относится к другому channel.
- `verify-release` не совместим с фактическим 13-file preview package и текущим Stable inventory без отдельного owner-approved adaptation (раздел 5).

## 4. Применимые гейты (Applicable Gate Subset)

Согласно `docs/quality/ACCEPTANCE.md`, для partial 0.x фиксируется применимое подмножество без заявления полного позднего gate.

| Gate | Статус для candidate v0.1.20 | Обоснование |
|------|------------------------------|--------------|
| **G0** | ✅ ACCEPTED | Текущий ROADMAP: spec/contracts accepted, ruleset active |
| **G1** | ✅ PASS для reviewed code bases; exact release Head PENDING | Исторический full route на `905f390`: [Scope 51964412422](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51964412422), [Fast 51964415851](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51964415851), [Production 51963958123](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51963958123). Новые code packages имеют отдельные final-head routes (ниже). |
| **G2** | ⚪ NOT APPLICABLE | Protected inference исключен из local-only scope |
| **G3** | ✅ ACCEPTED для local-only; exact Stable candidate PARTIAL | Владелец принял локальный чат; текущий Stable artifact и Stable update path требуют отдельной привязки доказательств |
| **G4–G6** | ⚪ NOT APPLICABLE | Full platform scope deferred; offline discovery — только ограниченный G4-lite package, не G4 closure |
| **R1** | ⚪ NOT APPLICABLE | Protected path вне scope; #159 не закрыт |
| **T-REL / release acceptance** | 🟡 HOLD / PARTIAL | Asset/verifier contract не подтверждён, runbook отсутствует, Stable real-network acceptance и independent review не выполнены |
| **Физическая приёмка** | 🟡 Owner-recorded PASS; для exact candidate PARTIAL | [#365](https://github.com/dreamkinRU/drmLLMstudio/pull/365) записывает 13/13 PASS, но exact artifact SHA не закреплён, а referenced runbook отсутствует |

Дополнительные final-head full routes:

- PR #355, Head `200f9a0cf0c375ecb44f0b5c330ce9de47a3f67b`: [Scope 51970568729](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51970568729), [Fast 51970568703](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51970568703), [Production 51970568771](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51970568771) — `success`; native source compile и publish jobs не выполнялись.
- PR #372, final Head `fbb7292d9c1cb3215215303f656f18289480a0f0`: [Scope 51972887350](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51972887350), [Fast 51972887375](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51972887375), [Production 51972887352](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51972887352) — `success`; Core/Windows, engineering, browser и desktop фактически `success`, publish jobs `skipped`.

Текущий `main 68eddb5` имеет [Scope 51973924612](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51973924612), [Fast 51973924584](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51973924584) и [Production 51973924629](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51973924629) в `success`, но full jobs — `skipped`. Это docs route, **не full CI PASS** для release.

Текущие documentation-only changed paths классифицируются как `full=false class=docs dod=strict security=true release=true reason=docs-only`. Для docs-only Strict compile-only jobs — NOT APPLICABLE по classifier, но independent review и strict evidence обязательны. Это отдельный вопрос от фактического publish route.

## 5. Artifact inventory, verify-release и one-click updater

Фактическая статическая сверка `portable_update.ps1` и `.github/workflows/desktop-candidate.yml` на `68eddb5`:

| Asset | Stable workflow | Updater `PortableNames` | SHA-256 coverage |
|-------|-----------------|--------------------------|------------------|
| `drmLLMstudio.exe` | Да | Да | В `SHA256SUMS.txt` |
| `drm-stdio-local-worker.exe` | Да | Да | В `SHA256SUMS.txt` |
| `README.md` | Да | Да | В `SHA256SUMS.txt` |
| `SHA256SUMS.txt` | Да | Да | Сам manifest; не hashed внутри себя |
| `drmSkinStudio.zip` | Да | Нет | Отдельный `drmSkinStudio.zip.sha256` |
| `drmSkinStudio.zip.sha256` | Да | Нет | Checksum для Skin ZIP |

- **Updater inventory:** 4 файла **включая** `SHA256SUMS.txt` и `README.md`.
- **Manifest payload:** 3 файла — EXE, worker и README.
- **Текущий Stable publish:** 6 assets = 4 updater files + 2 optional Skin assets. Внутренняя сверка current workflow — PASS.
- **Формулировка #375 «4 Portable-файла + SHA256SUMS.txt + README»:** README уже входит в updater inventory; итоговое число и состав при буквальном чтении неоднозначны. Это **OPEN owner decision**, а не повод угадывать 5/6/7 assets.
- **Modular preview:** отдельный 13-asset package; не входит в приведённый Stable inventory.

### Фактический `verify-release` на preview 745

Инструмент из merged PR #355 запущен на скачанном [`preview-modular-v0.1.20-745`](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/preview-modular-v0.1.20-745). Воспроизведение actual package: `gh release download preview-modular-v0.1.20-745 --dir <release>`, затем `python3 tools/engineering/runtime_shader_contract.py verify-release --assets <release> --sums <release>/SHA256SUMS.txt`.

| Проверка | Фактический результат | Интерпретация |
|----------|-----------------------|---------------|
| Actual release folder + original `SHA256SUMS.txt` | `exit=1`: `Runtime assets must be exactly the eight declared files`; release contains 13 files, original manifest contains 10 entries | **COMPATIBILITY FAIL / BLOCKING** для использования инструмента на фактическом package; это не evidence of hash mismatch |
| Filtered runtime-only 8 actual files + recomputed 8-entry manifest | `PASS release manifest: 8 assets match SHA256SUMS.txt` | PASS только для constrained runtime-only fixture |
| Tamper `drm-stdio-local-worker.exe` в filtered fixture | `exit=1`: `SHA-256 mismatch vs release manifest` | Ожидаемый negative PASS: инструмент обнаруживает изменение |
| Actual Stable v0.1.20 artifact | **NOT PUBLISHED / NOT RUN** | Stable artifact не опубликован и не проверен |

Owner options:

1. **Подтвердить текущий 6-asset contract** и отдельно решить, как verify actual Stable/modular inventory: адаптировать `verify-release` с regression tests либо использовать другой проверенный method.
2. **Задать другой inventory** — требуются явный список, совместимые changes workflow/updater/verifier и новые regression tests до publish.

Dynamic Windows updater verification на этом host — **NOT RUN**. Синтетический/filtered PASS не переносится на actual Stable package.

**Publish route blocker:** Stable `publish` требует `needs.scope.outputs.full == 'true'`, `github.event_name == 'push'` и `github.ref == 'refs/heads/main'`. Текущий docs-only diff даёт `full=false`, поэтому merge или снятие hold-marker само по себе **не опубликует Stable**. Нужен owner-approved route, который фактически даёт `full=true` на push; empty commit или ослабление classifier как обход gates не предлагаются.

## 6. Принятые риски и открытые dispositions

| Риск / requirement | Статус | Требуемое действие владельца |
|--------------------|--------|------------------------------|
| Неоднозначный asset contract | **BLOCKING** | Подтвердить текущий 6 assets либо задать явный другой inventory |
| `verify-release` не принимает actual 13-file/10-entry package | **BLOCKING** | Адаптировать verifier с tests либо утвердить другой verification method; filtered PASS недостаточен |
| Отсутствует `docs/quality/PHYSICAL_ACCEPTANCE_WIN10.ps1` | **BLOCKING evidence gap** | Восстановить runbook с exact artifact evidence либо исправить ссылки и заново привязать приёмку |
| Publish route `full=true` на exact publish SHA | **BLOCKING** | Сейчас docs-only diff даёт `full=false`; согласовать owner-approved release change/route |
| Текущий workflow ставит `draft=false --latest` сразу после create, до real-network acceptance | **OPEN** | Если latest должен ждать acceptance, нужен owner-approved workflow change; иначе явно принять post-publish risk |
| Stable real-network update, restart, idempotence, rollback и SQLite preservation | **NOT RUN** | Выполнить до publish на эквивалентном candidate либо утвердить mandatory post-publish gate |
| Independent review текущего release | **NOT RUN** | Независимое review либо новый явный owner override на exact Head; override #324 автоматически не переносится |
| Signed/verified artifact inventory и dependency manifest/SBOM | **NOT PROVIDED** | Предоставить артефакты либо явно зафиксировать owner disposition; SHA-256 не является signature/trust proof |
| Modular → non-modular Stable migration | **HIGH RISK / HOLD** | Не смешивать старые modular DLL с другим EXE; использовать только полный проверенный package |
| Mapping owner physical PASS на exact Stable artifact | **PARTIAL** | Зафиксировать artifact SHA/digests, Windows/WebView2/GPU/driver и raw runbook evidence |
| Discovery TOCTOU и physical mutation | **LIMITATION / NOT RUN** | Не заявлять protected identity; при расширении scope выполнить отдельную native acceptance |
| Native compile/decode/loader/Vulkan | **NOT RUN / EXCLUDED** | Не включать эти capabilities в release claims без нового owner-approved gate |

## 7. Обязательные проверки и publish-чеклист

### Предварительные проверки

- [x] Версия `0.1.20` и diff `v0.1.19..68eddb5` сверены; 342 файла и product commits mapped в release notes.
- [x] Статическая сверка current updater/workflow inventory выполнена; внутреннее соответствие 4+2 подтверждено.
- [x] `verify-release` фактически запущен на preview 745; actual compatibility FAIL, filtered PASS и tamper negative задокументированы без false PASS.
- [x] Final-head full routes для PR #355 и PR #372 проверены; их job boundaries сохранены.
- [x] Текущие applicable Scope/Fast/Production routes на `68eddb5` зелёные; их docs-only предел задокументирован.
- [ ] Applicable Strict docs-only Scope/evidence на exact release Head завершены; independent review/owner disposition получены.
- [ ] Владелец подтвердил asset contract и verification method из раздела 5.
- [ ] Фактический publish route на push SHA даёт `full=true` и required jobs PASS; docs-only `full=false` не используется как publish evidence.
- [ ] Missing runbook восстановлен или ссылки исправлены; physical evidence привязан к exact artifact.
- [ ] Stable real-network update/restart/idempotence/rollback/SQLite evidence получен либо утверждён mandatory post-publish plan.
- [ ] Independent review завершён либо новый owner override явно записан на exact Head.
- [ ] SBOM/signature/verified-inventory disposition записан владельцем.
- [ ] Отдельное owner decision на publish и отдельное approved изменение для снятия `stable-publish: hold`.

### Stable publish checklist — не draft, не prerelease

- [ ] Tag ровно `v0.1.20`, target — фактический owner-approved publish SHA; версия в `tauri.conf.json` совпадает.
- [ ] Release create/edit завершается с readback `draft=false`, `prerelease=false`. Если `latest` должен ждать successful gates, текущий workflow требует owner-approved change: сейчас `draft=false --latest` выполняется сразу после create.
- [ ] Присутствуют owner-confirmed assets. Для текущего workflow это ровно 6 файлов из таблицы раздела 5; любой другой список требует нового approved diff.
- [ ] `README.md` присутствует и его SHA-256 есть в `SHA256SUMS.txt`.
- [ ] Updater inventory содержит EXE, worker, README и `SHA256SUMS.txt`; manifest payload/hashes проходят фактическую проверку на release assets.
- [ ] Optional Skin ZIP и `.sha256` присутствуют только если владелец подтвердил текущий 6-asset contract; они не добавляются в updater manifest.
- [ ] Modular 13 assets не смешиваются с non-modular Stable package без нового явного scope decision.
- [ ] Post-publish digest/readback всех assets, install/launch, real network update/restart/idempotence/rollback и SQLite preservation выполнены.
- [ ] При любом FAIL release не удаляется автоматически; требуется owner review и явный rollback/hotfix decision.

## 8. Аргументы publish / HOLD и план

### Аргументы за publish после закрытия blockers

- Product diff от `v0.1.19` разобран, включая new offline discovery/GGUF identity и merged native static contract.
- Final-head full routes для PR #355 и PR #372 зелёные; Core/Windows, engineering, browser и desktop для discovery фактически выполнены.
- Owner-recorded physical scenarios 13/13 и modular real-network update/rollback PASS существуют и могут быть переиспользованы только в своих доказанных границах.
- Текущий Stable workflow внутренне согласован: 4 updater files включая manifest/README и 2 optional Skin assets.

### Аргументы за текущий HOLD — рекомендация агента

- Actual `verify-release` на preview 745 завершается compatibility FAIL; filtered PASS не доказывает actual Stable/modular package.
- Asset wording в #375 неоднозначен, а referenced physical runbook отсутствует.
- На текущем `main` full jobs `skipped`; текущий docs-only diff даёт `full=false`, а Stable publish требует `full=true` + push в `main`.
- Stable real-network path, independent review и SBOM/signature disposition не закрыты.
- Новые discovery/native capabilities имеют явные physical/execution limitations, которые нельзя скрывать ради publish.

### План только после явного owner decision

1. Зафиксировать asset contract, verification method и закрыть evidence gaps.
2. Получить applicable Strict docs-only evidence, independent review или новый explicit owner override.
3. Согласовать owner-approved publish route, который на actual push SHA даёт `full=true`; отдельно одобрить снятие hold. Empty commit или ослабление gates как обход не использовать.
4. Merge в `main` → контролируемый Stable publish → readback `draft=false`, `prerelease=false`, assets/digests/`latest`.
5. Выполнить real network update/restart/idempotence/rollback и SQLite preservation. При FAIL — owner review; автоматическое удаление release не выполнять.

## 9. Installation, update, user data и rollback

- **Install/launch:** исторические executable smoke и owner physical evidence существуют; install/launch exact Stable artifact — PENDING.
- **Uninstall:** удаление Portable каталога и optional Skin ZIP не должно удалять `%APPDATA%/drmLLMstudio/history.sqlite3`; проверка на current candidate — NOT RUN.
- **Backup:** перед update сохранить полный Portable catalog и SQLite history. Точный runbook сейчас отсутствует, поэтому процедура не считается доказанной.
- **Update/migration:** Stable `v0.1.19 → v0.1.20` — NOT RUN. Modular preview acceptance относится к другому channel и не доказывает non-modular Stable migration.
- **Discovery:** read-only scan не копирует и не изменяет user model files; manual registration имеет file I/O/rehash cost и не закрывает protected TOCTOU.
- **Rollback:** предыдущий `v0.1.19` остаётся опубликованным. Для recovery использовать полный проверенный package в отдельном каталоге с сохранением user data; modular DLL и non-modular EXE не смешивать. Удаление/перезапись release требует отдельного owner decision.
- **User data:** SQLite schema v3 helpers и fixtures добавлены в PR #352, но общий one-click result остаётся PARTIAL; фактическое сохранение history на Stable path требует отдельного evidence.

## 10. Решение владельца

**Текущая рекомендация: HOLD.** Предыдущий owner HOLD не отменён этим manifest.

- [ ] Подтвердить текущий 6-asset contract и разрешить закрытие оставшихся gates.
- [ ] Выбрать verification method для actual Stable/modular inventory: адаптация `verify-release` с tests либо другой проверенный method.
- [ ] Согласовать owner-approved publish route с `full=true` на push; текущий docs-only `full=false` не публикует Stable.
- [ ] Задать другой asset inventory и разрешить совместимые workflow/updater/verifier changes.
- [ ] Оставить HOLD без публикации.
- [ ] Выдать новый explicit owner override независимого gate на exact Head — отдельным текстом, не выводится из #324.

**Owner publish decision:** **NOT GIVEN / HOLD REMAINS**. Публикация, republish, delete, workflow dispatch и удаление hold-marker агентом не выполнялись.
