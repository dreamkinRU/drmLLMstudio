# Release notes

Changelog опубликованных релизов живёт в git рядом с кодом и проходит обычное ревью.

## Конвенция

- При PR с бампом версии («release: bump version X.Y.Z → …») добавляйте файл `vX.Y.Z.md` — текст описания релиза (markdown).
- Publish job (`.github/workflows/desktop-candidate.yml`, job `publish`) подхватывает файл автоматически: `gh release create --notes-file docs/releases/vX.Y.Z.md`.
- Перед созданием нового Stable release `tools/engineering/check_release_ready.py` fail-closed проверяет совпадение версии `tauri.conf.json` и имени notes file, все SHA-256 из `SHA256SUMS.txt`, skin archive/sidecar и формирует exact `publishAssets` из `release-ready.json`. Hardcoded asset list и fallback notes не используются.
- Строка `<!-- stable-publish: hold -->` в notes file останавливает Stable publish до `gh release create/edit` с FAIL readiness gate. Marker удаляется только отдельным owner-approved изменением после согласованного release delivery. Уже опубликованный tag по-прежнему завершает job без повторной публикации.
- Если notes file отсутствует или его версия не совпадает с `tauri.conf.json`, новый publish завершается ошибкой. Запасной текст больше не публикуется.
- Файл ревьюится в том же PR, что и бамп версии, поэтому описание релиза видно до публикации.

## Modular Preview publish

- Job `modular_publish_verify` в `.github/workflows/desktop-candidate.yml` выполняет verify exact artifact только на выделенной PR-ветке. `.github/workflows/modular-publish.yml` является manual-only `workflow_dispatch`; automatic PR/push publish не добавляется.
- Manual dispatch требует exact `expected_main_sha` — 40-hex SHA `main`, отдельно approved владельцем для этого запуска. Оба flags `false` выполняют только verify. Publish требует `confirm_publish=true` и `confirm_accept=false`; accept-only существующего release требует `confirm_accept=true` и `confirm_publish=false`, всегда с dispatch из `refs/heads/main`. Одновременный `true` останавливает verify с ошибкой; publish или accept не запускаются. Текущий candidate зафиксирован как artifact `17807633269`, run `51682554532`, tag `preview-modular-v0.1.20-745` и source SHA `ebb1389c9bae9424e8907a6a2926a53ac4cc0766`.
- Verify, publish, accept и accept_existing сверяют фактический SHA `main` через GitHub API с `expected_main_sha`; для dispatch с `main` также требуется совпадение `github.sha`, а перед `gh release create` проверка повторяется. Candidate source tree остаётся pinned к `2504bf848324e5a87fd61d0538d3311ed89a7a24`; самоссылающееся сравнение `HEAD^{tree}` не используется. При изменении `main` нужен новый owner-approved `expected_main_sha`, при истечении artifact — новый candidate.
- Accept-only сначала проверяет existing release: published prerelease, exact source SHA, 13 имён assets, pinned SHA-256 manifest/EXE/Skin и все internal hashes. Файлы проверяет тот же `verify_modular_candidate.ps1`, что и candidate; отдельные Git bash `find/sha256sum` не дублируются. Job `accept_existing` не вызывает `gh release create` или `gh release edit` и не изменяет release.
- Перед publish проверяются artifact digest, 13 файлов, все hashes и EXE build tag.
- Publish создаёт prerelease с `--latest=false`, после чего отдельный job проверяет real network update, restart, idempotence и rollback. При отказе acceptance release автоматически не удаляется; требуется owner review.
- Modular publish не снимает `stable-publish: hold` и не публикует Stable. Actions artifact сам по себе не является Release.

## История релизов

https://github.com/dreamkinRU/drmLLMstudio/releases

<!-- cache-validation-pr2: trivial change for issue #338 пункт 1 -->
<!-- This PR tests that unchanged cache inputs produce cache HITs -->
<!-- and that private ref-scoped keys remain isolated between PRs -->
