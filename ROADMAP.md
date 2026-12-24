# ROADMAP — drmLLMstudio

> Текущее состояние `main`, releases, PR, issues и CI запрашивается через [STATE_SOURCE](docs/engineering/STATE_SOURCE.md). Ниже сохранены продуктовый план и исторические статус-блоки; они не являются актуальным checkpoint или назначением на повторную работу.

## Исторический статус готовности релиза (snapshot 2026-12-23 11:15 UTC)

**Исторический стабильный релиз на snapshot:** `v0.1.14` (Latest, опубликован 2026-12-22T22:56:47Z, commit `421b7acc`).
**Scope:** partial 0.x local-only portable — см. [Release Scope Manifest](docs/quality/RELEASE_SCOPE_MANIFEST_v0.1.13.md)

### Гейт-матрица (partial 0.x scope, owner-accepted)

| Гейт | Статус | Комментарий | Issue |
|------|--------|-------------|-------|
| **G0** | ✅ **ACCEPTED** (2026-12-22) | Closure record заполнен (commit 29ba691). Ruleset 30260524 active. Роли: dreamkinRU (single-owner). Решения 109/110 accepted. | [#282](https://github.com/dreamkinRU/drmLLMstudio/issues/282) closed |
| **G1** | ✅ PASS (code-level) | CI зелёный, тесты проходят. | — |
| **G2** | ⚪ NOT APPLICABLE | Protected inference исключен из scope v0.1.13 (local-only). | [#283](https://github.com/dreamkinRU/drmLLMstudio/issues/283) |
| **G3** | ✅ ACCEPTED (owner) | Локальный чат принят владельцем (v0.1.9–v0.1.12). Protected CHAT-06 — NOT APPLICABLE. | [#285](https://github.com/dreamkinRU/drmLLMstudio/issues/285) |
| **G4–G6** | ⚪ NOT APPLICABLE | Full platform scope, deferred. | — |
| **R1** | ⚪ NOT APPLICABLE | Protected path исключен из scope v0.1.13. Возвращается при расширении scope. | [#283](https://github.com/dreamkinRU/drmLLMstudio/issues/283) |

### Прогресс по блокерам

1. **G0 closure** — [#282](https://github.com/dreamkinRU/drmLLMstudio/issues/282): ✅ **ЗАКРЫТ** (2026-12-22). Closure record ACCEPTED, commit 29ba691.
2. **R1 focus** — [#283](https://github.com/dreamkinRU/drmLLMstudio/issues/283): ✅ NOT APPLICABLE для v0.1.13. Открыт как tracking для возврата в scope.
3. **P0 issues** — [#284](https://github.com/dreamkinRU/drmLLMstudio/issues/284): ✅ **ЗАКРЫТ**. #259 (PR #280) + #225 (PR #228) оба resolved.
4. **Release hold** — [#285](https://github.com/dreamkinRU/drmLLMstudio/issues/285): ✅ Условия выполнены. Ожидает финального owner decision на публикацию.

### Условия публикации v0.1.13 — ВСЕ ВЫПОЛНЕНЫ ✅

- [x] Branch protection активна (ruleset 30260524)
- [x] G0 closure record ACCEPTED (commit 29ba691)
- [x] CI зелёный на main
- [x] #259 wire-фикс vlit (PR #280)
- [x] #225 чат GGUF исправлен (PR #228)
- [x] Release Scope Manifest в main (commit 36d8b5f)
- [x] **Owner final decision: ДА → v0.1.13 опубликован (commit cb7ce5e)**

### Релиз v0.1.13

- **Тег:** `v0.1.13` · **Коммит:** `cb7ce5e` · **Дата:** 2026-12-22T20:52:13Z
- **Артефакты:** `drmLLMstudio.exe`, `drm-stdio-local-worker.exe`, `README.md`, `SHA256SUMS.txt`
- **Ссылка:** https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.13
- [x] **#225 (чат GGUF регрессии) — закрыт** 2026-12-22 (PR #228)
- [x] Владелец подписывает [Release Scope Manifest](docs/quality/RELEASE_SCOPE_MANIFEST_v0.1.13.md) — подписан владельцем 2026-12-23 (PR #294, commit `b2ff3d9`)
- **Post-release note (ревью 2026-12-22):** fix'ы PR #250 (`624e744`) и PR #290 (`24bfc7e`) влиты после тега `cb7ce5e` и в v0.1.13 не вошли — вошли в v0.1.14. Fast/browser FAIL на `624e744` (Playwright click timeout, run 51170353809) сменился зелёными Fast+Production на `24bfc7e` после PR #290. Digest'и assets релиза сверены с `SHA256SUMS.txt` — совпадают.

### Релиз v0.1.14

- **Тег:** `v0.1.14` · **Коммит:** `421b7acc` · **Дата:** 2026-12-22T22:56:47Z
- **Артефакты:** `drmLLMstudio.exe`, `drm-stdio-local-worker.exe`, `README.md`, `SHA256SUMS.txt`
- **Ссылка:** https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.14
- **Вошло после v0.1.13:** fix #290 (skin rollback, `24bfc7e`), fix #250 (SkinStudio state composition, `624e744`), docs-sync #293 (`e9b996a`), подпись владельца в манифесте #294 (`b2ff3d9`)
- **One-click update:** `drm-stdio-local-worker.exe` SHA-256 совпадает с v0.1.13 — updater пропустит его загрузку; обновится только `drmLLMstudio.exe` (бамп версии). Digest'и assets сверены с `SHA256SUMS.txt` — совпадают.
- **CI:** Fast run 51191358369 ✅ · Production run 51191358358 ✅ — publish job создал релиз автоматически как Latest.
- **Notes:** changelog добавлен владельцем в UI 2026-12-23 (правка релизов через API сессии недоступна).

### Сессия 2026-12-22/23 — после v0.1.14 (инфраструктура, native-фиксы, приёмка)

- **В main, ожидает релиза v0.1.15:** native-фиксы #291 (Qwen3 thinking recovery в Auto stream, merge `f771c42`) и #292 (fixture admission gate, merge `d36f87e`). Worker.exe при этом изменится. Flow: PR с бампом версии + `docs/releases/v0.1.15.md` → явное «да» владельца → автопубликация CI.
- **#289 и #259 закрыты как accepted (2026-12-23):** физическая приёмка владельца на Windows 10 + RX 7800 XT / Vulkan; модель Qwen3.8-27B-Q4_K_M (SHA-256 `e00082f7…`), architecture `qwen35`, шаблон с `<think>`/`</think>`; бинарь с фиксом верифицирован хешем worker `7786b153…`; [evidence packet](https://github.com/dreamkinRU/drmLLMstudio/issues/289#issuecomment-7990299524). Остаточный риск reasoning-only на непроверенных промптах принят владельцем.
- **CI-гейт (#297, `fba688d`, исторический):** тогда docs-only PR получали обязательный `desktop`. Текущая маршрутизация определяется `scope-candidate.yml` и `scope_gate.py`; этот исторический блок не является инструкцией для новых PR.
- **Release notes (#298, `4178eef`):** publish job берёт описание релиза из `docs/releases/vX.Y.Z.md`, если файл есть (конвенция: [docs/releases/README.md](docs/releases/README.md)); fallback на прежний текст сохранён.
- **Триаж issues (2026-12-23):** закрыты 16 устаревших — #224, #260, #245 (superseded) и #76–#101, #150, #165, #170 (оркестраторная эра, заменена DEVELOPMENT_REGULATION.md). Открыты 6: #159 (R1, вне scope), #6 (CI), #2 (Visual handoff), #223/#189 (процессные решения владельца), #25 (epic Local-first Runtime — на решение владельца). Открытых PR нет.
- **Startup для следующих лидов:** [STATE_SOURCE](docs/engineering/STATE_SOURCE.md) и фактический GitHub readback; [исторический handoff](docs/engineering/LEAD_MASTER_HANDOFF.md) использовать только как evidence.

---

## Продуктовая очередь (сверять с актуальным GitHub state)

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
