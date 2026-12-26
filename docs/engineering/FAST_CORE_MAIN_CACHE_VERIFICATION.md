# Проверка кэша точного main для Fast Core

Статус: **чтение точного main VERIFIED на `f388dc3`; остальная приёмка issue #6 OPEN**.

## Назначение

Независимо проверить одностороннее чтение точного main, добавленное в #279, без изменения собираемых исходников и без записи в кэш main из PR.

## Исходная точка

- `main`: `c0305304c275c9c67af628c824f7f8b10ebff635`.
- Прогрев: [Fast 51138614150](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51138614150), SUCCESS.
- В необработанном журнале прогрева сохранён ключ `drm-private-v1-core-1.85.0-…-refs/heads/main-dfe90af3843905365101ba6c602be831384e25c06cfc7403e8c3b81dbf28cdbf`.

## Изоляция эксперимента

Этот PR изменяет только данный документ. `Cargo.toml`, `Cargo.lock`, `crates/**`, `.cargo/**`, `rust-toolchain*`, `.github/ci/core-source-times.py`, `.github/workflows/core-candidate.yml` и `.github/ci/environment.json` остаются идентичными `main`, поэтому content hash входных данных сборки не меняется.

## Требуемый сценарий

1. Основное восстановление для нового PR ref: MISS.
2. `Restore exact verified main compiled core outputs`: точный HIT по ключу прогрева, без `restore-keys`.
3. Save успешного результата только под основным ключом этого PR; запись ключа main запрещена.
4. Все gates сборки, тестов, smoke, Clippy и форматирования выполняются; в необработанном журнале фиксируются ключи, строки компилятора и длительности.

## Фактический результат чтения точного main

- Head `f388dc3c30eec34e8cca5f0a20dcc17fe05d9651`, [Fast 51140922800](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51140922800): **SUCCESS**.
- Основной `refs/pull/281/merge-dfe90af…`: **MISS**.
- Точный `refs/heads/main-dfe90af3843905365101ba6c602be831384e25c06cfc7403e8c3b81dbf28cdbf`: **HIT**, восстановлен именно этот ключ.
- Save выполнен только под `refs/pull/281/merge-dfe90af…`; ключ main из PR не записан.
- Восстановление timestamps исходников, сборка, тесты, smoke, Clippy и форматирование: **PASS**; engineering **32/32**; **0** строк Compiling, Core job 1m38s.

Вывод: узкое чтение точного main фактически подтверждено. Остальные приёмочные случаи issue #6 это не закрывает: независимую изоляцию двух PR, изменённый lockfile/холодный кэш, разделение CPU/Vulkan и сравнение доказательств cold/warm. Финальный head только с документацией и его CI связаны в теле PR.
