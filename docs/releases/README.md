# Release notes

Changelog опубликованных релизов живёт в git рядом с кодом и проходит обычное ревью.

## Конвенция

- При PR с бампом версии («release: bump version X.Y.Z → …») добавляйте файл `vX.Y.Z.md` — текст описания релиза (markdown).
- Publish job (`.github/workflows/desktop-candidate.yml`, job `publish`) подхватывает файл автоматически: `gh release create --notes-file docs/releases/vX.Y.Z.md`.
- Строка `<!-- stable-publish: hold -->` в notes file останавливает Stable publish до `gh release create/edit` с сообщением `no release created`. Marker удаляется только отдельным owner-approved изменением после согласованного release delivery.
- Если файла нет, публикуется запасной текст «Individual Portable files for in-app hash-based updates.» — поведение до этого изменения сохранено.
- Файл ревьюится в том же PR, что и бамп версии, поэтому описание релиза видно до публикации.

## История релизов

https://github.com/dreamkinRU/drmLLMstudio/releases
