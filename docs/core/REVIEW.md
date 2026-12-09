# Итоговое архитектурное ревью Core

Проверенная основа main: [71b0211](https://github.com/dreamkinRU/drmLLMstudio/commit/71b0211da7e9df04b5c9840f24fef371d458d33e), 8 декабря 2026. Прочитаны README, ROADMAP, AGENTS, docs/DECISIONS, docs/product/WORKFLOW, docs/visual/ARCHITECTURE, AUDITOR, EVIDENCE, PERFORMANCE, packages/visual/AGENTS. В дереве 14 файлов, production Rust/Cargo/workers отсутствуют. PR #1 объединён. На момент проверки не было открытых PR. Это ревью документации и согласованных принципов, не аудит работающего кода. 99/100 решений; S06-10 остаётся формально открытым, S10-10 регулирует эволюцию.

## Риски и проектные меры

| ID | Приоритет | Риск | Предлагаемое устранение |
|---|---|---|---|
| REV-01 | Critical | Подписанный движок обрабатывает недоверенные данные | Раздельное доверие к коду и данным; доказанная обязательная изоляция до операции |
| REV-02 | Critical | Recovery зависит от повреждённого Core | Независимый launcher, crash consistency в Core |
| REV-03 | Critical | Артефакт изменён после проверки | Проверка реально открытого файла; invalidation; TOCTOU policy |
| REV-04 | High | Универсальный контракт скрывает различия backend | Явные capabilities, отсутствие имитации |
| REV-05 | High | Strata API/GPU не подтверждены | Исследование отдельно от критического пути G3 |
| REV-06 | High | Различные свойства sandboxrs/MXC | Отдельные тесты, единый policy contract, fail closed |
| REV-07 | High | Конкуренция планировщиков | Governor допускает, Scheduler упорядочивает, engine вычисляет |
| REV-08 | High | Дублирование операции/оплаты | Operation ID, сверка исхода, не повторять неизвестный результат автоматически |
| REV-09 | High | Неограниченный streaming или чрезмерный I/O | Bounded canonical text, snapshots, checkpoints, durability boundary |
| REV-10 | High | Внешний процесс занимает VRAM | Reservation vs observed vs enforced, обработка OOM |
| REV-11 | Medium | Дублирование реестров правил | Общие метаданные, доменные исполнители |
| REV-12 | Medium | Разрастание инфраструктуры | Vertical slices и lazy activation |

Это потенциальные риски проекта, не обнаруженные уязвимости в production-коде.

## Design integration и расхождения

Существующая Visual Architecture совместима с Core на уровне принципов. Universal Command System вызывает типизированные операции, полномочия определяет Policy Engine; UI не выполняет OS-команды самостоятельно. Performance Inspector использует read-only metrics Core/Platform, не дублирует Governor. Visual Runtime не зависит от Studio. Контракты Rust→TS согласовывать с Contracts и Visual; не менять packages/visual и docs/visual без отдельного scope. Semantic Color Engine, .drmskin, DarkReader compatibility и Universal Settings — решения Design, точные схемы принадлежат Visual.

README/ROADMAP/docs/DECISIONS в исходной main ещё не содержат новые решения Core, версия в них не назначена. Целевой v1.0 обсуждался в Core; требуется общепродуктовая синхронизация (Design раньше оставлял номер открытым). Scope-Based Quality Gates в старых docs PROPOSED, в S09-09 APPROVED. .drmskin, путь docs/visual/prototypes и развитие эталонов с обязательным сравнением согласованы в Design обсуждениях, не утверждаем их фактическое внесение в Visual-файлы. PM и технические права/required checks не подтверждены. 

## Оценка

Экспертные баллы проектного замысла, не измерения: Architecture 4.6×20%; Security 3.6×10%; Performance 4.4×25%; Stability 4.3×15%; Testing 4.6×5%; Maintainability 4.1×25%. Пересчёт: 0.92+0.36+1.10+0.645+0.23+1.025 = 4.28/5. Предыдущее ревью по указанным тогда баллам: 4.18/5. Критические нарушения не компенсируются средним баллом. Нативные тесты, inference, sandbox, GPU, quality, recovery: NOT RUN. Фактическая совместимость Strata/MXC/sandboxrs не доказана. 

## Заключение

Фундаментальное проектирование достаточно для подготовки первого вертикального сценария; открытые вопросы и критерии в [IMPLEMENTATION](IMPLEMENTATION.md). Не создавать пустую инфраструктуру, не считать PR документации готовой архитектурой G0 или работающим продуктом. Новые детали и план задач PROPOSED. 


## MTS review follow-up
109/110 после S11; новое ревью спецификации (не кода) выявило 22 замечания. Проект корректирующей редакции 0.2 и остаточные условия: [G0_REVIEW](../quality/G0_REVIEW.md). S11-09 разрешает последовательные 0.x. Независимое joint review и нативные тесты не проведены.
