# drmLLMstudio

Новый самостоятельный настольный продукт, разработка с нуля. Не наследует исходники, зависимости, CI, историю и нумерацию релизов прежнего проекта. Первый вклад — дизайн-база Visual; продуктовые модули вне Visual определяет Product Manager совместно с владельцем. Согласованы последовательные публичные релизы 0.x до v1.0; конкретный номер первого выпуска ещё не назначен.

- [ROADMAP.md](ROADMAP.md) — первоначальный визуальный план.
- [AGENTS.md](AGENTS.md) — предложенные общие правила внешних разработчиков.
- [Архитектура Visual](docs/visual/ARCHITECTURE.md).
- [Эталоны интерфейса](docs/visual/references/README.md).
- [Visual Auditor](docs/visual/AUDITOR.md), [Performance Inspector](docs/visual/PERFORMANCE.md).
- [Координация продукта](docs/product/WORKFLOW.md), [решения и вопросы](docs/DECISIONS.md).
- [Доказательства и методика визуальной проверки](docs/visual/EVIDENCE.md).

В main остаются документация и эталоны. В prepatch #1 добавлен минимальный Rust bootstrap-кандидат; это ещё не подтверждённое работающее приложение. Лицензия репозитория: [LICENSE](LICENSE).

## Проект единого ТЗ
- [MTS 0.2](docs/SPECIFICATION.md) — проект на совместное ревью.
- [Core decisions](docs/core/DECISIONS.md) — 109 утверждённых решений; [requirements](docs/REQUIREMENTS.md), [tasks](docs/product/TASKS.md), [acceptance](docs/quality/ACCEPTANCE.md), [G0 review](docs/quality/G0_REVIEW.md).
- Документационный prepatch #1 не является релизом, G0 OPEN; реализация и нативные испытания не подтверждены.

- [CORE-01: bootstrap candidate](docs/core/CORE_01.md) — исходники первого минимального Rust runtime, инструкция сборки и честный статус проверок (NOT RUN).
