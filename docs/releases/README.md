# Release notes

Changelog опубликованных релизов живёт в git рядом с кодом и проходит обычное ревью.

## Конвенция

- При PR с бампом версии («release: bump version X.Y.Z → …») добавляйте файл `vX.Y.Z.md` — текст описания релиза (markdown).
- Publish job (`.github/workflows/desktop-candidate.yml`, job `publish`) подхватывает файл автоматически: `gh release create --notes-file docs/releases/vX.Y.Z.md`.
- Строка `<!-- stable-publish: hold -->` в notes file останавливает Stable publish до `gh release create/edit` с сообщением `no release created`. Marker удаляется только отдельным owner-approved изменением после согласованного release delivery.
- Если файла нет, публикуется запасной текст «Individual Portable files for in-app hash-based updates.» — поведение до этого изменения сохранено.
- Файл ревьюится в том же PR, что и бамп версии, поэтому описание релиза видно до публикации.

## Modular Preview publish

- Job `modular_publish_verify` в `.github/workflows/desktop-candidate.yml` выполняет verify exact artifact только на выделенной PR-ветке. `.github/workflows/modular-publish.yml` является manual-only `workflow_dispatch`; automatic PR/push publish не добавляется.
- Фактический publish требует ручного `workflow_dispatch` с `confirm_publish=true` после отдельного owner approval. Текущий candidate зафиксирован как artifact `17807633269`, run `51682554532`, tag `preview-modular-v0.1.20-745` и source SHA `ebb1389c9bae9424e8907a6a2926a53ac4cc0766`.
- Перед publish проверяются artifact digest, 13 файлов, все hashes, EXE build tag и совпадение дерева `main` с approved candidate. При изменении `main` или истечении artifact нужен новый candidate, а не обход проверки.
- Publish создаёт prerelease с `--latest=false`, после чего отдельный job проверяет real network update, restart, idempotence и rollback. При отказе acceptance release автоматически не удаляется; требуется owner review.
- Modular publish не снимает `stable-publish: hold` и не публикует Stable. Actions artifact сам по себе не является Release.

## История релизов

https://github.com/dreamkinRU/drmLLMstudio/releases
