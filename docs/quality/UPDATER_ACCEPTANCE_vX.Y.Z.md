# Шаблон post-publish приёмки one-click updater vX.Y.Z

Скопировать файл в `docs/quality/UPDATER_ACCEPTANCE_vX.Y.Z.md` для следующего релиза, заменить все placeholders и удалить инструкции только после заполнения фактическими доказательствами. Пример заполнения: [v0.1.21](UPDATER_ACCEPTANCE_v0.1.21.md). Шаблон сам по себе не является PASS и не разрешает публикацию.

## 1. Идентичность candidate

| Поле | Значение |
|---|---|
| Baseline / target | `vPREVIOUS` → `vX.Y.Z` |
| Baseline / target source SHA | `BASE_SHA` / `TARGET_SHA` |
| `apps/desktop/src-tauri/tauri.conf.json` | `X.Y.Z` |
| Release type | Stable: `draft=false`, `prerelease=false` |
| Published UTC | `YYYY-MM-DDTHH:MM:SSZ` |
| Base / acceptance Head | `BASE_SHA` / `ACCEPTANCE_HEAD_SHA` |
| Статус | **NOT RUN** до фактического прогона |

Зафиксировать included/excluded capabilities, REQ/task IDs, known limitations, applicable gates и links на changes с предыдущего релиза. Optional Skin assets не добавлять в Portable inventory без явного contract change.

## 2. Assets и метрики

| Метрика | Ожидание | Факт | Evidence |
|---|---:|---:|---|
| Target inventory bytes | `TOTAL_BYTES` | NOT RUN | `EVIDENCE_JSON` |
| Downloaded bytes | `DOWNLOAD_BYTES` | NOT RUN | `EVIDENCE_JSON` |
| Reused bytes | `REUSED_BYTES` | NOT RUN | `EVIDENCE_JSON` |
| Downloaded file names | `DOWNLOADED_FILES` | NOT RUN | `EVIDENCE_JSON` |
| Reused file names | `REUSED_FILES` | NOT RUN | `EVIDENCE_JSON` |
| SQLite SHA-256 до/после | `SQLITE_SHA256` | NOT RUN | `EVIDENCE_JSON` |

Отдельно указать, входит ли `SHA256SUMS.txt` в `downloadedFileNames` и payload count. Harness должен вычислить ожидание из actual asset sizes/digests, а не копировать значения из предыдущего релиза.

## 3. Automation и runbook

- [Stable acceptance harness](../../apps/desktop/scripts/accept_stable_release.ps1): обновить pinned baseline/target/SHA и проверить соответствие `tauri.conf.json` перед запуском.
- [Portable update tests](../../apps/desktop/scripts/test_portable_update.ps1): запустить полный suite на Windows PowerShell 5.1.
- [Win10 runbook](UPDATER_ACCEPTANCE_WIN10.ps1): создать versioned copy с новыми tags/SHA; не запускать старый pinned wrapper для другого релиза.
- [SQLite acceptance helper](../../apps/desktop/scripts/update_sqlite_acceptance.py): выполнить `create` и read-only `verify` для schema/content/bytes.

Обязательная последовательность: baseline download → target check → differential stage → apply → actual EXE `--self-check` → restart → build-tag identity → repeat check → explicit rollback → fault recovery. Работать только в disposable catalog с copied SQLite; release create/edit/delete и workflow dispatch запрещены.

## 4. Обязательная тестовая матрица

| Сценарий | Минимальный критерий | Результат / ссылка |
|---|---|---|
| Stable tag ordering | Stable `vX.Y.Z` и numeric Preview suffix сортируются без cast всего tag | NOT RUN |
| Tolerant local manifest | Extra `app.css` skipped, valid hashes сохранены; strict staged manifest rejects extras | NOT RUN |
| Corrupted download | Same-length tamper даёт SHA-256 mismatch; baseline unchanged; failed stage cleanup доказана Rust helper test | NOT RUN |
| Apply self-check | Actual EXE self-check PASS; process restart наблюдается | NOT RUN |
| Post-apply identity | `tauri.conf.json == applied version`; strict manifest entries/hashes совпали | NOT RUN |
| Idempotence | Повторный `Prepare-Portable -CheckOnly`, используемый `check_portable_update`, возвращает `current` и `downloadBytes=0` | NOT RUN |
| Tauri IPC | Повторный `check_portable_update` через actual UI возвращает `current` | NOT RUN — manual gate |
| Interrupted apply | Leftover `next/backup` не перезаписывается; `Restore-PortableFiles` восстанавливает baseline; stage удаляется только после readback | NOT RUN |
| Explicit rollback | Target → baseline с exact hashes и user sentinel | NOT RUN |
| SQLite preservation | Schema/`quick_check`/rows/migrations и exact bytes сохранены; source DB unchanged | NOT RUN |

Process facade в unit fixture не считается actual EXE E2E. Deterministic leftover fixture не доказывает power-loss atomicity. Actual Tauri IPC и физический UI checklist нельзя подменять прямым вызовом PowerShell.

## 5. Windows PowerShell 5.1 правила

- Все новые `.ps1` сохранять с UTF-8 BOM; для кириллицы BOM обязателен. Запустить `python -m unittest discover -s tools/engineering -p "test_ps1_encoding.py"` из root или соответствующий CI step.
- Switch parameters в моках объявлять только как `[switch]` (`-PassThru`, `-Wait`, `-UseBasicParsing` и аналогичные).
- `[long]` применять только к numeric run suffix/bytes, никогда к whole tag вроде `v0.1.20`. Version comparison выполнять через `[version]` numeric part.
- Parse всех изменённых scripts выполнять через `[System.Management.Automation.Language.Parser]::ParseFile` на Windows PowerShell 5.1.

## 6. Проверки перед review

```powershell
cargo test --workspace --locked
npm test --prefix packages/visual
python -m unittest discover -s tools/engineering
```

```powershell
.\apps\desktop\scripts\test_portable_update.ps1
```

Desktop Rust tests для stage lifecycle запускаются из `apps/desktop/src-tauri` через `cargo test --release --locked` в applicable CI. `SKIPPED` job не записывать как PASS.

## 7. Evidence и решение

| Gate | Статус | Exact SHA / run / reviewer |
|---|---|---|
| Scope / Fast / Production | NOT RUN | `CI_LINKS` |
| Windows PS parse и fault suite | NOT RUN | `WINDOWS_JOB_LOG` |
| Real-network harness | NOT RUN | `EVIDENCE_JSON` |
| Manual Tauri IPC/UI/SQLite | NOT RUN | `MANUAL_EVIDENCE` |
| Independent review | NOT RUN | `REVIEW_LINK` |
| Owner acceptance | NOT RUN | `OWNER_DECISION` |

При FAIL сохранить stage/backup и raw log, восстановить baseline только после readback и не удалять release. SHA-256 detects corruption, но не заменяет signature/SBOM/trust proof. Protected R1/SEC-01/TRUST-01 и physical GPU/Vulkan gates остаются отдельными.
