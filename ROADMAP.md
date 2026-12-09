# ROADMAP — drmLLMstudio

Первоначальный вклад Visual. Все этапы реализации OPEN, локальные ID предварительные. Общий план, задачи и зависимости координирует назначаемый владельцем Product Manager. Версия первого релиза и сроки не назначены.

| ID | Этап | Результат |
|---|---|---|
| VIS-01 | Visual Foundation | React/TypeScript/CSS/SVG, два настоящих референсных рендера, Playwright |
| VIS-02 | Design System | Токены, компоненты, Element & Effect Library, доступность |
| VIS-03 | Skin Engine + Runtime | Декларативные конфигурации, генерация, импорт/экспорт, версии, откат |
| VIS-04 | Layout Engine | Drag & Drop, resize, вложенность, сетка, группы, undo/redo, профили |
| VIS-05 | Visual Auditor | Правила, Rule Editor, Rule Validator, независимые тесты |
| VIS-06 | Performance Inspector | Реальные замеры, предупреждения, Invisible Optimization first, сравнения |
| VIS-07 | Visual Studio | Basic/Advanced в общей панели настроек, живой preview, аудит |
| VIS-08 | Integration & Quality | Регрессии, доступность, ресурсы, нативная проверка с Platform, восстановление |

Playwright и соответствующие тесты добавлять одновременно с функциональностью. Не ожидать финального этапа. До готовности контрактов Visual использует безопасные fixtures. Потребности в Tauri, Rust, IPC, телеметрии, хранилище и CI передавать PM, не менять чужую область.

Дальний backlog: drmAgentVisial — возможный помощник по визуальным улучшениям; AI/LLM в редакторе и отдельный AI-аудитор исключены из текущей реализации.

[Архитектура](docs/visual/ARCHITECTURE.md) · [Решения](docs/DECISIONS.md).


## Общепродуктовый план (MTS 0.2, PROPOSED)
Визуальные VIS-01…08 выше сохраняются без изменения scope. [Core + product task graph](docs/product/TASKS.md) и [acceptance](docs/quality/ACCEPTANCE.md): G0 specification/contract acceptance; G1 Core; G2 protected native smoke; G3 First Console; G4 Reference Platform; G5 measured optimization; G6 Production. Strata research parallel, no G3 dependency. Публичные 0.x только по согласованному release scope. Все implementation stages OPEN. [MTS](docs/SPECIFICATION.md).
