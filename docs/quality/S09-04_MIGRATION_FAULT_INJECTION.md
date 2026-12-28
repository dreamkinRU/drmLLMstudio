# S09-04 — SQLite migration fault injection

## Область и статус

Base: `75f7081da57b804e7aa7cfc31d7b81d8e4053cbe`. Локальный результат: **PASS**. Exact Head и remote CI фиксируются в focused PR.

Проверяется миграция `drm-storage` v1 → v3 в одной `Immediate` transaction. Fault hook существует только под `cfg(test)`; ordinary `cargo check -p drm-storage` подтверждает, что production build не содержит hook. Child process получает fault point через environment, parent выполняет фактический `Child::kill()` до `commit`.

## Фактические сценарии

| Fault point | Инъекция | Проверки после kill | Результат |
|---|---|---|---|
| После `user_version=2` | Actual child kill внутри незавершённой transaction | `user_version=1`; только migration v1; нет `generations_by_session`; нет `owner_id`; legacy session/generation и prompt сохранены; `quick_check=ok` | PASS |
| После `user_version=3`, до commit | Actual child kill внутри незавершённой transaction | Те же rollback/invariant проверки; partial v3 не виден | PASS |
| Retry после каждого kill | Повторный `open()` на том же файле | Успешная миграция на v3; index/column созданы; legacy prompt сохранён; legacy owner остаётся `NULL` | PASS |

## Команды и результаты

```text
cargo test --locked -p drm-storage migration_fault_tests -- --nocapture
PASS: 2 passed; 0 failed; 1 ignored (child-only fixture)

cargo test --locked -p drm-storage
PASS: 21 passed; 0 failed; 1 ignored (child-only fixture)

cargo check --locked -p drm-storage
PASS
```

`ignored` относится только к child-only helper, который родитель запускает явно с `--ignored --exact`; это не пропущенный fault scenario. Оба parent scenarios выполнены и проходят.

## Границы доказательства

Доказан процессный kill на двух детерминированных границах transaction и последующий retry. Не доказаны power loss, OS crash, повреждение диска, multi-file atomicity и физическое Windows acceptance. Новых падений не найдено; issues не созданы. Owner acceptance и remote CI остаются отдельными gates.
