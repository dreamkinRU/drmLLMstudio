# WP A7 — Ecosystem integration: аудит и контракт (wave 2)

## Аудит drmBuildManager (Builder)
- Portable-сборщик drmLLMstudio (+ себя) для Windows 10 x64; сборка на машине пользователя.
- Run manifest на каждый успешный build: workspace/profile/revision + SHA-256 всех outputs; запуск EXE только по проверенному manifest, иначе backup без ложного PASS.
- Каналы обновлений Stable `latest` / opt-in `preview`; differential-апдейт по SHA-256; downgrade запрещён.
- Минимальная совместимая версия Builder для Studio: v0.1.29 (см. `MIN_BUILDER_VERSION`).

## GitUniverse
- Отдельного репо drmGitUniverse нет; ближайший проект — `dreamkinRU/drmGitGraf`. Интеграция с ним требует отдельной авторизации (вне scope этого пакета).

## Launch contract (реализован в crates/drm-ecosystem)
- `discover_builder(root)` — discovery portable-установки Builder (drmBuildManager.exe + version.txt).
- `build_request(revision, profile)` — BuildRequest {project="drmLLMstudio", exact revision (40-hex), Fast|Production}.
- `verify_run_manifest(manifest, revision, base)` — project ID, exact revision, SHA-256 + размер каждого output.
- `build_artifacts_dir(root, revision, profile)` — пути logs/artifacts: release/<sha>/<fast|production>.
- `is_compatible(version)` — semver-gate Builder ≥ v0.1.29.
- Build launch/status исполняет сам Builder (внешний процесс); Studio выступает заказчиком и верификатором manifest.

## Ограничения
- Availability проверяется по наличию exe; реальный запуск Builder — следующий шаг (внешний процесс, отдельная авторизация).
- Версия Builder читается из version.txt рядом с exe.
