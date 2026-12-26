# Post-publish приёмка one-click updater v0.1.21

## Статус и граница

Base документации: `b3f93833fc20e0206b96d582b7fa0df31626ec74`. Добавлены automated harness, локальные regression/fault tests и native Windows PowerShell 5.1 runbook. До фактического запуска на Windows статус live-приёмки — **NOT RUN**; этот документ сам по себе не является доказательством PASS. Точные CI run/job и независимое review фиксируются в task PR.

Область — только local Product First Portable `v0.1.20 → v0.1.21`. Скрипты читают публичные Release API/assets и пишут отчёт локально; publication, release edit/delete и workflow dispatch не выполняются. Protected R1/SEC-01/TRUST-01 gates не меняются и не закрываются.

## Пinned releases и известные исправления

| Роль | Tag | Source SHA | Published UTC |
|---|---|---|---|
| Baseline | [v0.1.20](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.20) | `2104fac1224b9ac48cad085d59ca7e29906c9447` | 2026-12-26T17:48:57Z |
| Target | [v0.1.21](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.21) | `b1ef83cc9d08fee3c98575e79679a398014cceee` | 2026-12-26T18:39:52Z |

- [#386](https://github.com/dreamkinRU/drmLLMstudio/pull/386): stable tags `v0.1.20`/`v0.1.21` сортируются как `[version]`, без Int64-cast numeric suffix. Live harness использует automatic Stable selection и останавливается, если latest Stable уже не `v0.1.21`.
- [#387](https://github.com/dreamkinRU/drmLLMstudio/pull/387): установленный локальный manifest читается tolerant; добавленный `app.css` не ломает update. Strict validation staged target manifest остаётся обязательной.
- Подробности релиза: [v0.1.21 release notes](../releases/v0.1.21.md).

## Артефакты и ожидаемые метрики текущего diff

Updater inventory — ровно `drmLLMstudio.exe`, `drm-stdio-local-worker.exe`, `README.md`, `SHA256SUMS.txt`. Optional Skin Studio assets вне inventory.

| Метрика | Фактическое ожидание для published `v0.1.20 → v0.1.21` |
|---|---:|
| Target inventory | 62 149 440 bytes |
| Downloaded | 12 233 983 bytes |
| Reused locally | 49 915 457 bytes |
| Downloaded files | `drmLLMstudio.exe`, `SHA256SUMS.txt` |
| Reused files | `drm-stdio-local-worker.exe`, `README.md` |

Harness вычисляет ожидание из actual asset sizes/digests перед проверкой и сравнивает его с `Prepare-Portable`; значения выше описывают текущий published diff, не заменяют динамическую сверку. В JSON разделены `downloadedPayloadFiles=1` и полный `downloadedFileNames` из двух имён: служебный `SHA256SUMS.txt` учитывается в bytes/list, но не в payload count. `reusedPayloadFiles=2` относится к worker и README.

## Компоненты

- [Automated Stable harness](../../apps/desktop/scripts/accept_stable_release.ps1): real public download, check, differential stage, apply, actual EXE `--self-check`, restart, build-tag identity, idempotence, explicit rollback, corrupted-staged-hash recovery и interrupted stage-leftover recovery. Работает на Windows PowerShell 5.1 без Python и без новых packages.
- [Win10 manual runbook](UPDATER_ACCEPTANCE_WIN10.ps1): native PS 5.1 wrapper с pinned SHA и ручным UI/SQLite/independent-review checklist.
- [Portable update tests](../../apps/desktop/scripts/test_portable_update.ps1): локальные filesystem/network/process-facade fixtures, включая corrupted download, self-check failure, interrupted apply и SQLite schema-v3 content verification через существующий [helper](../../apps/desktop/scripts/update_sqlite_acceptance.py).
- [Desktop CI](../../.github/workflows/desktop-candidate.yml): parse всех изменённых PS scripts через Windows PowerShell 5.1 и запуск расширенного `test_portable_update.ps1`. Live network/UI acceptance не запускается неявно на каждом PR.
- [Шаблон следующего релиза](UPDATER_ACCEPTANCE_vX.Y.Z.md): placeholders для tags/SHA/metrics, mandatory fault matrix и WinPS 5.1 encoding/mock/tag rules.

## Запуск на Windows 10 x64

Закройте drmLLMstudio и дождитесь checkpoint/закрытия SQLite WAL. `SourceSqlite` должен быть существующим регулярным SQLite 3 файлом; harness отклоняет непустой `-wal`, копирует DB в disposable APPDATA и сверяет SHA-256 источника до/после. Реальный Portable catalog и исходный DB не изменяются.

Из корня repository в **Windows PowerShell 5.1**:

```powershell
$db = "$env:APPDATA\drmLLMstudio\history.sqlite3"
.\docs\quality\UPDATER_ACCEPTANCE_WIN10.ps1 -SourceSqlite $db
```

Прямой запуск automated harness:

```powershell
$db = "$env:APPDATA\drmLLMstudio\history.sqlite3"
.\apps\desktop\scripts\accept_stable_release.ps1 `
  -SourceSqlite $db `
  -EvidenceDir "$env:USERPROFILE\drm-updater-acceptance"
```

Локальный regression/fault suite:

```powershell
.\apps\desktop\scripts\test_portable_update.ps1
```

Для suite используется уже существующий repository Python helper для creation/read-only verification schema-v3 fixture; новых зависимостей runbook/live harness не требуют.

## Последовательность и тестовая матрица

| Сценарий | Локальный automated fixture | Live Stable harness | Критерий |
|---|---|---|---|
| Stable tag sort #386 | `v0.1.21`, `v0.1.20`, Preview numeric ordering | Automatic latest Stable pinned to target | Нет Int64 conversion; выбран exact target |
| Tolerant local manifest #387 | Extra `app.css` skipped; strict read rejects | Extra entry перед update | Update продолжается; staged strict manifest не ослаблен |
| Download → check → stage | Mock release/download, actual hashes/files | Real baseline/target assets | Exact bytes и file names; unchanged worker/README reused |
| Apply → self-check → restart | Filesystem real; process facade **simulated**; `tauri.conf.json` и strict manifest readback | Actual released EXE + post-apply version/manifest evidence | Target hashes, `--self-check`, running restarted process и `--verify-build-tag` |
| Idempotence | Repeated `Prepare-Portable -CheckOnly` payload после apply; actual Tauri IPC — manual gate | Repeated automatic check; `tauriIpc=NOT RUN` в JSON | `status=current`, `downloadBytes=0`; UI `check_portable_update` подтверждается отдельно |
| Corrupted download | Same-length tamper → SHA-256 mismatch и partial stage; Rust helper test доказывает failed-stage cleanup | Same-length corrupted staged EXE → Apply recovery | Baseline files/SQLite сохранены; corrupted self-check не запускается; rollback restart |
| Self-check failure | Exit 23 после replacement | Не injectируется в published EXE | Automatic restore и restart baseline |
| Interrupted apply | Exclusive lock после partial replacement и отдельный leftover `next/backup` recovery | Leftover `next` + `backup`: repeat stage rejected, `Restore-PortableFiles` readback | Handled error делает restore/restart/cleanup; leftover fixture сохраняет backup до явного recovery и только потом удаляет stage |
| Explicit rollback | Replace → Restore | Target → baseline copy | Exact baseline hashes и user sentinel |
| SQLite preservation | Schema v3, `quick_check`, rows/migrations и bytes | Owner-supplied DB byte hash до/после | Нет изменения DB; source DB также unchanged |

Simulated process facade в локальном fixture **не является real EXE E2E**. Real self-check/restart доказывается только live harness на Windows. Прямой `Prepare-Portable -CheckOnly` тестирует payload, используемый `check_portable_update`, но не заменяет actual Tauri IPC: повторный UI check=`current` остаётся обязательным manual gate вместе с физическим UI checklist и independent review.

## Evidence JSON и cleanup

Отчёт `UPDATER_ACCEPTANCE_v0.1.21_<UTC>.json` содержит baseline/target SHA, `targetTotalBytes`, `downloadBytes`, downloaded/reused file names и counts, restart process IDs, scenario results, SQLite hashes, UTC completion и ошибку при FAIL. Блок `postApply` фиксирует `tauriConfigVersion`, `manifestEntries` и `manifestSha256`; `tauriIpc=NOT RUN` сохраняет границу до manual UI evidence. Секреты, tokens и содержимое history в отчёт не включаются.

- WorkDir — уникальный disposable catalog; на PASS payload удаляется, если не задан `-KeepPayload`.
- EvidenceDir должен быть вне WorkDir; JSON сохраняется после cleanup.
- При FAIL payload и `.drm-portable-update` сохраняются для recovery и содержат копию supplied SQLite; доступ к ним нужно ограничить и удалить после owner-approved recovery.
- Останавливаются только процессы `drmLLMstudio.exe`, чей exact path находится внутри unique WorkDir; чужие приложения не завершаются.

## Откат и ограничения

При hash/self-check/interruption FAIL updater должен восстановить baseline и перезапустить его. При recovery error остановиться, сохранить stage/backup и передать exact path владельцу; release не удалять и не перезаписывать. Ручной rollback выполняется на отдельной baseline copy через `Replace-PortableFiles` → `Restore-PortableFiles` с readback hashes.

Leftover-stage case — deterministic fixture прерванного apply, не доказательство транзакции при реальном отключении питания. Не доказываются: power-loss atomicity, цифровая подпись/SBOM, protected AppContainer/DRMF, физический GPU/Vulkan и полное G6. SHA-256 detects corruption, но не заменяет signature/trust proof. См. [acceptance rules](ACCEPTANCE.md) и [R1 native acceptance plan](../engineering/R1_NATIVE_ACCEPTANCE_PLAN.md).

Итоговый physical acceptance остаётся **PARTIAL**, пока manual UI/SQLite checklist, raw evidence и независимое review не отмечены PASS на exact release artifact.
