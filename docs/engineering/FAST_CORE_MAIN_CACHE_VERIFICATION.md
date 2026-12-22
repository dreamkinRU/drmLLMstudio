# Проверка exact-main cache для Fast Core

Статус: **PROPOSED / NOT RUN**.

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

До прикрепления сырого лога этого PR приёмка остаётся **NOT RUN**. Статус workflow сам по себе не считается доказательством exact main HIT.
