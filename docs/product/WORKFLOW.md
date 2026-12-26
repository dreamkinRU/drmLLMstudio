# Координация продукта — стартовое предложение

Владелец запросил Product Manager, выдающего задания всем внешним исполнителям, включая Visual. Это роль разработки, а не внутренний агент приложения. Конкретная личность и технический механизм не назначены.

| Роль | Ответственность |
|---|---|
| Product Owner | Стратегия и окончательные решения |
| Product Manager | Декомпозиция, назначения, зависимости, приоритеты, критерии, эскалация |
| Visual | UI/UX, дизайн-система, визуальные инструменты, аудит оформления, тесты |
| Core | Системная логика, данные, команды, Rust, storage |
| Platform | Tauri, ОС, нативная сборка |
| Contracts | Общие типизированные границы |
| Security / QA / CI | Технические политики, независимые проверки |

Границы остальных ролей предлагаются и не назначают людей. PM координирует потребности Visual с другими исполнителями. Внешний агент не получает системные полномочия из текста инструкций.

Карточка задачи: ID, цель, ответственный, scope файлов, исключения, зависимости, критерии, доказательства, риски, rollback, статус и ссылки. Для Lightweight достаточно ID, owner, changed paths, классификатора и ссылки на Scope result; расширенный evidence packet обязателен только для Strict release/security. При значимых альтернативах запросить выбор. Поток: владелец → PM → задача → временная ветка/worktree → PR → применимые проверки → приёмка/эскалация → согласованный merge. Worktree не является security sandbox; CODEOWNERS указывает ревьюеров, но не запрещает запись.

Scope-Based Quality Gates действуют через `scope-candidate.yml` и `tools/engineering/scope_gate.py`. Docs-only и разрешённый label `small` получают lightweight checks без полного Core/Desktop CI. Standard code получает применимые Fast/targeted checks и сохраняет существующие full-route Production gates без Strict evidence packet. Strict release/security сохраняет комплексные интеграционные, independent и physical gates. Classifier завершается fail-closed при неизвестном diff; label `small` не действует на sensitive paths. Required checks и CodeQL settings владельца должны быть сопоставлены с новой маршрутизацией, а skipped full job нельзя считать full PASS.

Отчёты: прямые ссылки на PR, Files changed, коммиты, файлы и проверки; явно указывать незапущенное, отклонения и самостоятельные решения. [Открытые вопросы](../DECISIONS.md).

## Уточнение процесса S11

S11-01 — выделенный PM; S11-02 — Projects+Issues+Engineering Registry; S11-07 — общий контракт и совместное ревью; S11-08 — защищённый main и делегированное ревью. S09-09 scope-based gates одобрены. [Хартия PM](PRODUCT_MANAGER.md) и [граф задач](TASKS.md) предлагают единственных accountable owners и авторитетные поля статуса. Фактические назначения, grants, настройка Projects и независимые reviewers ожидаются; этот документ не даёт permissions. G0 acceptance отделена от разрешения на запись или merge.
