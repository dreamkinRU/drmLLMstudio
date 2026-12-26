# Release Scope Manifest — v0.1.20

- **Дата:** 2026-12-26
- **Владелец:** dreamkinRU
- **Candidate base:** `dae74e68a0d462ae6590a6ed7999963ddd473544`
- **Статус:** **HOLD / NOT READY FOR PUBLISH** — подготовка без публикации; Stable `v0.1.20` отсутствует, `stable-publish: hold` сохранён. Exact release Head и digests артефактов фиксируются в release PR и CI, а не самоссылающимся SHA внутри этого файла.

---

## 1. Release ID

- **Версия:** `v0.1.20`; `apps/desktop/src-tauri/tauri.conf.json` содержит `0.1.20`.
- **Тип:** Windows Portable individual files с отдельным optional `drmSkinStudio.zip` в текущем workflow; итоговый asset contract требует подтверждения владельца (раздел 5).
- **Платформа:** Windows 10/11 x64. Owner-recorded hardware evidence: Windows 10 x64, WebView2, RX 7800 XT; другая hardware matrix не заявляется.
- **Предыдущий Stable:** [`v0.1.19`](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.19), tag commit `b87a43b6d632b7bd584af095e19476390c153c00`.
- **Сравнение:** `v0.1.19..dae74e6` — 332 файла, `+4388/-11688`; значительная часть удалений относится к cleanup orchestrator-era tools.
- **License:** Apache-2.0 (`LICENSE`).
- **Scope:** local-only Windows Portable, GGUF inference CPU/Vulkan; protected inference вне scope.

## 2. Включено в scope (Included Capabilities)

| Capability | Статус | Evidence |
|------------|--------|----------|
| Локальный GGUF chat CPU/Vulkan, Stop и SQLite history | ✅ В scope | [Production 51963958123](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51963958123): native integration 25/25 и GGUF/Stop/SQLite acceptance PASS на code base `905f390`; product code после неё не менялся. Exact release Head требует нового full CI. |
| Skin Studio: 4 профиля, сохранённые версии, DnD, read-only Rule Editor, русская локализация и keyboard-accessible FilePicker | ✅ В scope | PR [#348](https://github.com/dreamkinRU/drmLLMstudio/pull/348), [#351](https://github.com/dreamkinRU/drmLLMstudio/pull/351), [#353](https://github.com/dreamkinRU/drmLLMstudio/pull/353); 60/60 browser checks. Owner-recorded 13/13 physical scenarios в [#365](https://github.com/dreamkinRU/drmLLMstudio/pull/365); mapping на exact Stable artifact — PARTIAL (разделы 4 и 6). |
| Performance Inspector: worker TTFT/prefill/decode, tokens/s, generated tokens, device VRAM и Core RAM; warnings VRAM ≥90% и TTFT >5000 ms | ✅ В scope | PR [#349](https://github.com/dreamkinRU/drmLLMstudio/pull/349) и [#352](https://github.com/dreamkinRU/drmLLMstudio/pull/352). Unknown значения остаются `null`/`—`, без демонстрационных подстановок. |
| Authenticated read-only Loopback `GET /api/performance` на `127.0.0.1` | ✅ В scope | PR [#349](https://github.com/dreamkinRU/drmLLMstudio/pull/349): token + Host/Origin + Core grant, deny-default `ReadPerformance`; inference/write routes не добавлены. Loopback tests 7/7 записаны в `SPRINT_ACCEPTANCE_2026-12-26.md`. |
| Differential updater: authoritative downloaded file names/bytes, modular channel preservation и SQLite acceptance helpers | 🟡 PARTIAL | PR [#329](https://github.com/dreamkinRU/drmLLMstudio/pull/329), [#333](https://github.com/dreamkinRU/drmLLMstudio/pull/333), [#334](https://github.com/dreamkinRU/drmLLMstudio/pull/334), [#352](https://github.com/dreamkinRU/drmLLMstudio/pull/352). Modular network acceptance PASS в [run 51899322924](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51899322924); Stable `v0.1.19 → v0.1.20` real-network update/restart/rollback — NOT RUN. |
| Modular `preview-modular-*` channel и recovery без Stable fallback | ✅ В коде; отдельный от Stable asset contract | PR [#329](https://github.com/dreamkinRU/drmLLMstudio/pull/329) и modular acceptance run выше. Existing preview содержит 13 assets; его нельзя выдавать за non-modular Stable package. |
| CI cache validation, cleanup неиспользуемых orchestrator-era tools/workflows и русская документация | ✅ Engineering scope | Issue [#338](https://github.com/dreamkinRU/drmLLMstudio/issues/338), PR [#335](https://github.com/dreamkinRU/drmLLMstudio/pull/335)–[#340](https://github.com/dreamkinRU/drmLLMstudio/pull/340), [#347](https://github.com/dreamkinRU/drmLLMstudio/pull/347)–[#363](https://github.com/dreamkinRU/drmLLMstudio/pull/363). |

## 3. Исключено из scope (Excluded / Deferred)

| Capability | Причина | Условие возврата |
|------------|---------|------------------|
| Protected inference AppContainer/DRMF, R1 SEC-01/TRUST-01 | [#159](https://github.com/dreamkinRU/drmLLMstudio/issues/159) остаётся BLOCKED и вне local-only scope | Отдельное расширение scope и закрытие mandatory native gates |
| G4–G6 full platform, model catalog/download, cross-engine, plugins и drmRecovery | Deferred для partial 0.x | Отдельные owner-approved G4–G6 packages |
| Редактирование пользовательских правил в Rule Editor | Сейчас read-only registry/findings viewer | Отдельная product task; в ROADMAP названа как расширенный Rule Editor |
| Hermetic Windows native compile и shader decode, integrity-only Runtime/Shader contract | [#354](https://github.com/dreamkinRU/drmLLMstudio/issues/354) / [PR #355](https://github.com/dreamkinRU/drmLLMstudio/pull/355) — Draft, не merged | Owner review и отдельный native acceptance |
| Benchmark Lab, Resource Simulator, G4-lite model discovery | Новая очередь после v0.1.20 | Отдельные measured/accepted tasks |
| Автоматическая загрузка Skin Studio assets через Portable updater | Skin ZIP и checksum вне `PortableNames` | Только явное изменение updater contract с новыми tests |

## 4. Применимые гейты (Applicable Gate Subset)

Согласно `docs/quality/ACCEPTANCE.md`, для partial 0.x фиксируется применимое подмножество без заявления полного позднего gate.

| Gate | Статус для candidate v0.1.20 | Обоснование |
|------|------------------------------|--------------|
| **G0** | ✅ ACCEPTED | Текущий ROADMAP: spec/contracts accepted, ruleset active |
| **G1** | ✅ PASS для code base; exact release Head PENDING | [Scope 51964412422](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51964412422), [Fast 51964415851](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51964415851), [Production 51963958123](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51963958123) — full route PASS на `905f390`. Diff `905f390..dae74e6` для `apps`, `packages`, `crates`, `tools/engineering`, `.github/workflows` пуст. |
| **G2** | ⚪ NOT APPLICABLE | Protected inference исключен из local-only scope |
| **G3** | ✅ ACCEPTED для local-only; exact Stable candidate PARTIAL | Владелец принял локальный чат; текущий Stable artifact и Stable update path требуют отдельной привязки доказательств |
| **G4–G6** | ⚪ NOT APPLICABLE | Full platform scope deferred |
| **R1** | ⚪ NOT APPLICABLE | Protected path вне scope; #159 не закрыт |
| **T-REL / release acceptance** | 🟡 HOLD / PARTIAL | Asset contract не подтверждён, referenced runbook отсутствует, Stable real-network acceptance и independent review не выполнены |
| **Физическая приёмка** | 🟡 Owner-recorded PASS; для exact candidate PARTIAL | [#365](https://github.com/dreamkinRU/drmLLMstudio/pull/365) записывает 13/13 PASS, но его description не закрепляет exact artifact SHA, а referenced `docs/quality/PHYSICAL_ACCEPTANCE_WIN10.ps1` отсутствует в `main` |

Текущий `main dae74e6` имеет [Scope 51969546006](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51969546006), [Fast 51969545991](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51969545991) и [Production 51969545940](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51969545940) в `success`, но full jobs в Fast/Production — `skipped`. Это Lightweight docs route, **не full CI PASS** для release.

Текущие changed paths классифицируются как `full=false class=docs dod=strict security=true release=true reason=docs-only`. Для docs-only Strict compile-only jobs — NOT APPLICABLE по classifier, но independent review и strict evidence обязательны. Это отдельный вопрос от фактического publish route.

## 5. Artifact inventory и one-click updater

Фактическая статическая сверка `portable_update.ps1` и `.github/workflows/desktop-candidate.yml` на `dae74e6`:

| Asset | Stable workflow | Updater `PortableNames` | SHA-256 coverage |
|-------|-----------------|--------------------------|------------------|
| `drmLLMstudio.exe` | Да | Да | В `SHA256SUMS.txt` |
| `drm-stdio-local-worker.exe` | Да | Да | В `SHA256SUMS.txt` |
| `README.md` | Да | Да | В `SHA256SUMS.txt` |
| `SHA256SUMS.txt` | Да | Да | Сам manifest; не hashed внутри себя |
| `drmSkinStudio.zip` | Да | Нет | Отдельный `drmSkinStudio.zip.sha256` |
| `drmSkinStudio.zip.sha256` | Да | Нет | Checksum для Skin ZIP |

- **Updater inventory:** 4 файла **включая** `SHA256SUMS.txt`.
- **Manifest payload:** 3 файла — EXE, worker и README.
- **Текущий Stable publish:** 6 assets = 4 updater files + 2 optional Skin assets. Внутренняя сверка current workflow — PASS.
- **Формулировка #367 «4 Portable-файла + SHA256SUMS.txt»:** при буквальном чтении это 5 assets, но четвёртый payload не указан. Это **OPEN owner decision**, а не доказанное совпадение.
- **Modular preview:** отдельный 13-asset package; не входит в приведённый Stable inventory.

Owner options:

1. **Подтвердить текущий 6-asset contract** — updater 4 файла включая manifest плюс 2 Skin assets; workflow не меняется.
2. **Задать другой inventory** — требуются явный список, совместимые changes workflow/updater и новые regression tests до publish.

Dynamic Windows updater verification на этом host — **NOT RUN**. `verify-release` из Draft PR #355 не использован: его `_exact_files` ожидает 8 Runtime/Shader files, а не Stable 4-file inventory; сам инструмент отсутствует в `main`.

**Publish route blocker:** Stable `publish` требует `needs.scope.outputs.full == 'true'`, `github.event_name == 'push'` и `github.ref == 'refs/heads/main'`. Текущий docs-only diff даёт `full=false`, поэтому merge или снятие hold-marker само по себе **не опубликует Stable**. Нужен owner-approved route, который фактически даёт `full=true` на push; empty commit или ослабление classifier как обход gates не предлагаются.

## 6. Принятые риски и открытые dispositions

| Риск / requirement | Статус | Требуемое действие владельца |
|--------------------|--------|------------------------------|
| Неоднозначный asset contract | **BLOCKING** | Выбрать option 1 или задать новый inventory из раздела 5 |
| Отсутствует `docs/quality/PHYSICAL_ACCEPTANCE_WIN10.ps1`, хотя на него ссылаются ROADMAP и acceptance docs | **BLOCKING evidence gap** | Восстановить runbook с exact artifact evidence либо исправить ссылки и заново привязать приёмку |
| Publish route `full=true` на exact publish SHA | **BLOCKING** | Сейчас docs-only diff даёт `full=false`, а publish требует `full=true` + push в `main`. Согласовать owner-approved release change/route; `skipped` не считать PASS |
| Stable real-network update, restart, idempotence, rollback и SQLite preservation | **NOT RUN** | Выполнить до publish на эквивалентном candidate либо утвердить обязательный post-publish gate; modular PASS не заменяет Stable path |
| Independent review текущего release | **NOT RUN** | Независимое review либо новый явный owner override на exact Head. Override #324 ограничен modular acceptance и автоматически не переносится |
| Signed/verified artifact inventory и dependency manifest/SBOM | **NOT PROVIDED** | Предоставить артефакты либо явно зафиксировать owner disposition; SHA-256 сам по себе не является signature/trust proof |
| Modular → non-modular Stable migration | **HIGH RISK / HOLD** | Не смешивать старые modular DLL с другим EXE; использовать только полный проверенный package |
| Mapping owner physical PASS на exact Stable artifact | **PARTIAL** | Зафиксировать artifact SHA/digests, Windows/WebView2/GPU/driver и raw runbook evidence |

## 7. Обязательные проверки перед публикацией

- [x] Версия `0.1.20` и diff `v0.1.19..dae74e6` сверены; product commits mapped в release notes.
- [x] Статическая сверка current updater/workflow inventory выполнена; внутреннее соответствие 4+2 подтверждено.
- [x] Product/CI diff после full-CI base `905f390` проверен и пуст.
- [x] Текущие applicable Scope/Fast/Production routes на `dae74e6` зелёные; их Lightweight предел задокументирован.
- [ ] Applicable Strict docs-only Scope/evidence на exact release Head завершены; independent review/owner disposition получены.
- [ ] Фактический publish route на push SHA даёт `full=true` и required jobs PASS; docs-only `full=false` не используется как publish evidence.
- [ ] Владелец подтвердил asset contract из раздела 5.
- [ ] Missing runbook восстановлен или ссылки исправлены; physical evidence привязан к exact artifact.
- [ ] Stable real-network update/restart/idempotence/rollback/SQLite evidence получен либо утверждён mandatory post-publish plan.
- [ ] Independent review завершён либо новый owner override явно записан на exact Head.
- [ ] SBOM/signature/verified-inventory disposition записан владельцем.
- [ ] Отдельное owner decision на publish и отдельное approved изменение для снятия `stable-publish: hold`.
- [ ] Post-publish readback всех assets/digests, `latest` и real update/rollback выполнен.

## 8. Аргументы publish / HOLD и план

### Аргументы за publish после закрытия blockers

- Product diff от `v0.1.19` разобран: Skin Studio, Performance Inspector, Loopback API, updater/modular channel и engineering cleanup отражены в notes.
- Product code не менялся после full-CI base `905f390`; исторические full routes зелёные.
- Owner-recorded physical scenarios 13/13 и modular real-network update/rollback PASS существуют и могут быть переиспользованы только в своих доказанных границах.
- Текущий Stable workflow внутренне согласован: 4 updater files включая manifest и 2 optional Skin assets.

### Аргументы за текущий HOLD — рекомендация агента

- Literal asset list из #367 не совпадает однозначно с code/workflow.
- Referenced physical runbook отсутствует, поэтому evidence chain для exact candidate неполна.
- На текущем `main` full jobs `skipped`; текущий docs-only diff даёт `full=false`, а Stable publish требует `full=true` + push в `main`. Publish route не подготовлен.
- Stable real-network path, independent review и SBOM/signature disposition не закрыты.

### План только после явного owner decision

1. Зафиксировать asset contract и закрыть evidence gaps.
2. Получить applicable Strict docs-only evidence, independent review или новый explicit owner override.
3. Согласовать owner-approved publish route, который на actual push SHA даёт `full=true`; отдельно одобрить снятие hold. Empty commit или ослабление gates как обход не использовать.
4. Merge в `main` → контролируемый Stable publish → readback assets/digests/`latest`.
5. Выполнить real network update/restart/idempotence/rollback и SQLite preservation. При FAIL — owner review; автоматическое удаление release не выполнять.

## 9. Installation, update, user data и rollback

- **Install/launch:** исторические executable smoke и owner physical evidence существуют; install/launch exact Stable artifact — PENDING.
- **Uninstall:** удаление Portable каталога и optional Skin ZIP не должно удалять `%APPDATA%/drmLLMstudio/history.sqlite3`; проверка на current candidate — NOT RUN.
- **Backup:** перед update сохранить полный Portable catalog и SQLite history. Точный runbook сейчас отсутствует, поэтому процедура не считается доказанной.
- **Update/migration:** Stable `v0.1.19 → v0.1.20` — NOT RUN. Modular preview acceptance относится к другому channel и не доказывает non-modular Stable migration.
- **Rollback:** предыдущий `v0.1.19` остаётся опубликованным. Для recovery использовать полный проверенный package в отдельном каталоге с сохранением user data; modular DLL и non-modular EXE не смешивать. Удаление/перезапись release требует отдельного owner decision.
- **User data:** SQLite schema v3 helpers и fixtures добавлены в PR #352, но общий one-click result остаётся PARTIAL; фактическое сохранение history на Stable path требует отдельного evidence.

## 10. Решение владельца

**Текущая рекомендация: HOLD.** Предыдущий owner HOLD не отменён этим manifest.

- [ ] Подтвердить текущий 6-asset contract и разрешить закрытие оставшихся gates.
- [ ] Согласовать owner-approved publish route с `full=true` на push; текущий docs-only `full=false` не публикует Stable.
- [ ] Задать другой asset inventory и разрешить совместимые workflow/updater changes.
- [ ] Оставить HOLD без публикации.
- [ ] Выдать новый explicit owner override независимого gate на exact Head — отдельным текстом, не выводится из #324.

**Owner publish decision:** **NOT GIVEN / HOLD REMAINS**. Публикация, republish, delete, workflow dispatch и удаление hold-marker агентом не выполнялись.
