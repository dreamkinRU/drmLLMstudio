# CI и выпуск DEV → RC → Stable

## Инвентаризация маршрутов

| Контур | Запуск | Состав проверок |
|---|---|---|
| DEV | `dev-candidate.yml`, PR в `develop` или `feature/*` | Классификация изменённых путей, `git diff --check`, синтаксис изменённых Python/JSON/JavaScript и адресные тесты CI/release-файлов. Без `npm ci`, компиляции Rust, nextest и публикации. |
| Fast | `core-candidate.yml`, `preview-fast.yml`, `scope-candidate.yml` | Классификатор, Core, engineering и применимые browser-проверки для прежних `main`-маршрутов. |
| Production | `desktop-candidate.yml` | Одна сборка или точное восстановление Desktop, native integration tests, smoke, Portable GGUF/SQLite и упаковка артефактов. |
| RC | `rc-candidate.yml`, только manual dispatch владельца с командой `Готовим релиз` | Проверяет успешные manual Fast и Production одного SHA, все выбранные jobs/step и точные artifact ID/digest. Упаковывает уже принятые Portable и Skin Studio без повторной компиляции. |
| Stable dry-run | `stable-rc-dry-run.yml`, только manual dispatch владельца в `develop` | Повторно проверяет RC run, ZIP digest, `rc-manifest.json`, все SHA-256, baseline CAS и версию. Выполняет локальный rollback dry-run без сетевых записей. |
| Stable publication | `stable-rc-publish.yml`, отдельный manual dispatch после всех gates | Глобальный `stable-publication-global` lock, точный RC ZIP digest, baseline/asset CAS, physical Windows 10 evidence и независимый exact-head review. Rollback выполняется только после ошибки начатой публикации. |

`core-candidate.yml`, `desktop-candidate.yml` и другие прежние PR-фильтры не запускают тяжёлые jobs для `develop` и `feature/*`. Устаревшие DEV-проверки отменяются через concurrency; manual Fast/Production не отменяются новым push. Прежние Stable/Preview publish routes сохранены до независимого ревью замены; legacy Stable publish и новый RC publish используют общий глобальный lock. Исторические read-only verification и закреплённые артефакты сохраняются.

## Кэши и инструменты

- Compile/target/EXE ключи включают runner image, toolchain, recipe и точные hashes входов. Широкие compiled-cache fallback и migration v2 удалены; существующие кэши не очищаются.
- Fallback остаётся только для download archives npm/Cargo. `--locked` и `npm ci` остаются авторитетными, а восстановленные native-компоненты дополнительно проверяются по SHA-256.
- Fast Core разрешает только одностороннее чтение точного `refs/heads/main` ключа при совпадении runner, Rust, исходников, workflow и environment. Запись PR остаётся ref-scoped.
- `cargo-nextest 0.9.100` устанавливается не через `cargo install`, а из официального prebuilt ZIP `cargo-nextest-0.9.100-x86_64-pc-windows-msvc.zip`. Размер `5570575` байт и SHA-256 `a201ee283a67c80cd879679947f4dde706a023e504677b5e8ee1f77b129a0ced` проверяются при каждом запуске. Ключ кэша содержит версию, платформу и этот digest, без `restore-keys`.

## RC-манифест и доказательства

`tools/engineering/rc_release.py` записывает project, cycle ID, source/tree SHA, version, blob SHA recipe/environment, provenance runs/jobs/artifacts, обязательные gates `fast`, `production`, `native`, `profile`, состав файлов, размер и SHA-256. `RC-SHA256SUMS.txt` покрывает исходный payload; `rc-manifest.json` дополнительно покрывает checksum-файл.

Stable dry-run принимает только тот же RC ZIP по точному run/artifact ID и digest. План содержит hashes candidate и baseline, `zero_rebuild=true`, `same_sha256=true`, `network_writes=0` и результат локального восстановления. `publication=NOT_RUN_DRY_RUN_ONLY`; пропущенный обязательный gate, extra/tampered файл, downgrade или изменённый baseline блокируют план.

Protected publication дополнительно требует `physical` и `review` gates. Physical evidence связывает Windows 10 PASS владельца с SHA-256 primary asset; review proof требует merged PR в `develop` и независимый `APPROVED` на точном source SHA. До первого mutation повторно проверяются release identity, asset digest и baseline CAS. Повтор уже опубликованного идентичного payload даёт `ALREADY_PUBLISHED` без новых записей. При ошибке после начала публикации создаётся readback rollback только собственной транзакции; ошибка preflight rollback не запускает.

Физические Windows 10/Vulkan-проверки, реальный RC, сетевая публикация и сетевой rollback в этом пакете не выполнялись и остаются `NOT RUN`. Publish-проверки выполнены только с mock transport. Локальные source/fixture-проверки не заменяют независимое ревью и приёмку владельца.
