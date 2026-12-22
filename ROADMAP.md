# ROADMAP — drmLLMstudio

## Статус готовности релиза (2026-12-22)

**Текущий стабильный релиз:** `v0.1.12` (Latest) — **candidate-not-accepted** по критериям ACCEPTANCE.md.

### Гейт-матрица

| Гейт | Статус | Блокирующая причина | Issue |
|------|--------|---------------------|-------|
| **G0** (спецификация/контракты) | 🔴 OPEN | Нет назначенных ролей, branch protection off, 109 решений не приняты | [#282](https://github.com/dreamkinRU/drmLLMstudio/issues/282) |
| **G1** (Core) | 🟡 PARTIAL | Код есть, CI зелёный, формальное закрытие требует независимой приёмки | — |
| **G2** (native smoke) | 🟡 PARTIAL | SEC-01/TRUST-01 не закрыты, реальный GGUF inference NOT RUN | [#283](https://github.com/dreamkinRU/drmLLMstudio/issues/283) |
| **G3** (First Console / CHAT-06) | 🔴 BLOCKED | Нет фактического user generation readiness gate; UI/history E2E не подтверждены | [#285](https://github.com/dreamkinRU/drmLLMstudio/issues/285) |
| **G4–G6** | ⚪ NOT RUN | Зависят от G3 | — |
| **R1 release readiness** | 🔴 BLOCKED | SEC-01, TRUST-01, CHAT-06 — все PARTIAL/BLOCKED | [#283](https://github.com/dreamkinRU/drmLLMstudio/issues/283) |

### Блокеры релиза (P0)

1. **G0 closure** — [#282](https://github.com/dreamkinRU/drmLLMstudio/issues/282): назначение PM/revizorov, branch protection, принятие 109 решений
2. **R1 focus** — [#283](https://github.com/dreamkinRU/drmLLMstudio/issues/283): SEC-01/TRUST-01, нужен Windows runner с физическим GPU
3. **P0 issues** — [#284](https://github.com/dreamkinRU/drmLLMstudio/issues/284): закрыть #259 (Qwen3.8) и #225 (чат GGUF) перед следующим релизом
4. **Release hold** — [#285](https://github.com/dreamkinRU/drmLLMstudio/issues/285): не публиковать v0.1.13+ до закрытия CHAT-06/G3

### Правило публикации

**Не публиковать v0.1.13+ до выполнения всех условий:**
- [ ] CHAT-06 закрыт (user generation readiness gate)
- [ ] G3 закрыт (First Console acceptance)  
- [ ] SEC-01 и TRUST-01 закрыты (R1)
- [ ] P0 issues #259 и #225 закрыты
- [ ] Владелец явно утвердил релиз

Patch-релизы (v0.1.12.x) для критических багфиксов допускаются с явного разрешения владельца, но маркируются как **candidate-not-accepted**.

---

## Текущая очередь разработки

**[Генеральный план и история восстановления](docs/product/recovery/README.md)** · [Сверка 54 задач и 109 решений](apps/desktop/src/visual/roadmap.json) · [Исходный граф G0–G6](docs/product/TASKS.md)

В Desktop откройте **Настройки → План разработки**. Первая цель — смена оформления за 100 мс без перезапуска модели. Далее следуют восстановление рабочих экранов, разделение Visual, адаптеров и Core, затем проверки по области изменений. Порог ещё требует проверки под нагрузкой в WebView2.

## Исторический план Visual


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


## Метрики агентной разработки (TEL, утверждено владельцем 2026-12-10)

Цель: измерить стоимость завершённой инженерной задачи до выбора места исполнения. Все этапы OPEN; сбор метрик не разрешает делегирование или автоматический offload. Не блокирует независимую продуктовую разработку. [Регламент разработки](docs/engineering/DEVELOPMENT_REGULATION.md).

| ID | Этап | Результат / критерий |
|---|---|---|
| TEL-01 | Контракт телеметрии | Версионированные task/attempt/trace/span ID, SHA, target, model, status, источник и качество измерения; тесты схемы |
| TEL-02 | Token Meter | Provider usage: input, cached input, output, reasoning при доступности; разрезы исходников, истории, инструментов, логов и повторов; null для неизвестного; отсутствие двойного счёта |
| TEL-03 | Time Meter | Монотонные интервалы queue, model, TTFT, tools, network, sync, build, test, CI, retry, recovery; p50/p95/p99, критический путь |
| TEL-04 | Resource Meter | CPU time/peak, RAM, GPU/VRAM, диск, сеть, энергия при наличии, локальная скорость prefill/generation; привязка к задаче |
| TEL-05 | Collector | SQLite/JSONL, совместимая с OpenTelemetry корреляция, дедупликация, устойчивость к повторам и сбоям, редактирование секретов |
| TEL-06 | Testing Center | Разрезы по задачам, операциям, моделям, исполнителям, попыткам, холодному/прогретому окружению; видимое качество данных |
| TEL-07 | Baseline | A: облако + GitHub API; B: облако + локальная среда; одинаковые SHA, задачи, критерии, версии и настройки; фактические usage при доступности |
| TEL-08 | Sync benchmark | C: облако + ПК; D: облако + ПК + локальная LLM; только после отдельного разрешения; измерение передачи, восстановления, накладных расходов |
| TEL-09 | Efficiency | Токены, время и стоимость на принятую задачу, first-pass success, retry overhead, context amplification, regression rate, cache hit rate |
| TEL-10 | Routing research | Сравнение A–D при одинаковом качестве; рекомендации по месту исполнения, без автоматической активации |

Зависимости: TEL-01 → TEL-02/03/04 → TEL-05 → TEL-06/07 → TEL-08/09 → TEL-10. TEL-08 требует готовности Sync Engine и отдельного разрешения владельца. Существующие G0–G6 не изменяются.

Пилот: 20 репрезентативных задач × 3 повтора × 4 режима = 240 запусков на состояние окружения (480 для холодного и прогретого). Начать с меньшего пилота A/B для проверки инструментирования. Не считать оценочные диапазоны фактическими замерами. Для ChatGPT без provider usage точный расход токенов неизвестен; оценки хранить отдельно. Сравнивать качество и полную стоимость, включая неуспешные попытки. Не хранить содержимое промптов, секреты и исходники в телеметрии по умолчанию.

## Архив кандидатов (вне main)

- [PR #155](https://github.com/dreamkinRU/drmLLMstudio/pull/155), ветка `engineering/agent-coordination-v2`: lease/CAS state machine для координации агентов — статус **«кандидат, не принят»**: код реализован и тестирован на legacy-base, приёмка не пройдена, домен суперседжен [регламентом разработки](docs/engineering/DEVELOPMENT_REGULATION.md). Хранится в ветке; в main не вливается.
- Standalone Web Lite (браузерный LLM, cloud-шлюз, собственная схема конфига и профили): статус **«кандидат, не принят»** — заменён браузерным монитором локальной версии (loopback, [дизайн](docs/engineering/LOOPBACK_MONITOR_DESIGN.md)); код сохранён в ветке `archive/web-lite-standalone-2026-12`, в main не вливается. Решение владельца, 2026-12-22.
