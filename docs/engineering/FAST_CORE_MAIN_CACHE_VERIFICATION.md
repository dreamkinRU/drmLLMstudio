# Проверка exact-main cache для Fast Core

Статус: **exact main read VERIFIED на `f388dc3`; остальная приёмка issue #6 OPEN**.

## Назначение

Независимо проверить одностороннее exact-main чтение, добавленное в #279, без изменения собираемых исходников и без записи в main cache из PR.

## Исходная точка

- `main`: `c0305304c275c9c67af628c824f7f8b10ebff635`.
- Warmup: [Fast 51138614150](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51138614150), SUCCESS.
- В raw log warmup сохранён ключ `drm-private-v1-core-1.85.0-…-refs/heads/main-dfe90af3843905365101ba6c602be831384e25c06cfc7403e8c3b81dbf28cdbf`.

## Изоляция эксперимента

Этот PR изменяет только данный документ. `Cargo.toml`, `Cargo.lock`, `crates/**`, `.cargo/**`, `rust-toolchain*`, `.github/ci/core-source-times.py`, `.github/workflows/core-candidate.yml` и `.github/ci/environment.json` остаются идентичными `main`, поэтому content hash build inputs не меняется.

## Требуемый сценарий

1. Primary restore для нового PR ref: MISS.
2. `Restore exact verified main compiled core outputs`: exact HIT по ключу warmup, без `restore-keys`.
3. Save успешного результата только под primary key этого PR; запись main key запрещена.
4. Все build/test/smoke/Clippy/format gates выполняются; в raw log фиксируются ключи, compiler lines и длительности.

## Фактический результат exact-main чтения

- Head `f388dc3c30eec34e8cca5f0a20dcc17fe05d9651`, [Fast 51140922800](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51140922800): **SUCCESS**.
- Primary `refs/pull/281/merge-dfe90af…`: **MISS**.
- Exact `refs/heads/main-dfe90af3843905365101ba6c602be831384e25c06cfc7403e8c3b81dbf28cdbf`: **HIT**, восстановлен именно этот key.
- Save выполнен только под `refs/pull/281/merge-dfe90af…`; main key из PR не записан.
- Source timestamps restore, build, tests, smoke, Clippy и Formatting: **PASS**; engineering **32/32**; **0 Compiling lines**, Core job 1m38s.

Вывод: узкое exact-main чтение фактически подтверждено. Это не закрывает остальные acceptance-кейсы issue #6: независимую изоляцию двух PR, changed lock/cold cache, CPU/Vulkan separation и сравнение cold/warm evidence. Финальный documentation-only head и его CI связаны в PR body.
