# ROADMAP — drmLLMstudio

## Актуальный checkpoint — 2026-12-24 18:15 UTC

> Этот раздел является текущей сводкой и supersedes более старые статус-блоки ниже. Предыдущие разделы сохранены как история; их даты и SHA описывают соответствующие прошлые состояния, а не сегодняшнее.

- **Main:** [`ca2afc07432c96cba86f02e76b94e4aff140512a`](https://github.com/dreamkinRU/drmLLMstudio/commit/ca2afc07432c96cba86f02e76b94e4aff140512a).
- **Stable:** [v0.1.18](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.18), target `b9e752160bf4fb784482c0ff607b451ec7c1312b`, опубликован `2026-12-24T15:44:24Z`.
- **Scope:** local-only Windows Portable; protected inference и R1 не входят в принятый release scope.

### Подтверждённое состояние

| Область | Статус | Доказательство |
|---|---|---|
| Продукт | **ACCEPTED для local-only scope.** Владелец прошёл Windows-приёмку реального CPU GGUF, streaming, Stop, SQLite reopen, Portable update/rollback и post-publish idempotent update. Это не приёмка protected inference или GPU. | [PR #321, release evidence](https://github.com/dreamkinRU/drmLLMstudio/pull/321#issuecomment-8038534787) |
| Main после Stable | Отличается от release target только documentation-only PR #322: четыре Markdown-файла, без functional code и version bump. | [PR #322](https://github.com/dreamkinRU/drmLLMstudio/pull/322), [post-merge evidence](https://github.com/dreamkinRU/drmLLMstudio/pull/322#issuecomment-8039040585) |
| CI текущего main | **PASS.** На `ca2afc0` завершены Fast и CodeQL; unsuccessful/pending checks нет. Production для documentation-only push **NOT APPLICABLE** по path filter. | [Fast 51620751126](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51620751126), [CodeQL 51620750208](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51620750208) |
| Поставка | Modular Preview/Bridge acceptance влит в #317; Hybrid Studio templates — в #320; v0.1.18 — в #321; русская документация Hybrid Studio — в #322. | [#317](https://github.com/dreamkinRU/drmLLMstudio/pull/317), [#320](https://github.com/dreamkinRU/drmLLMstudio/pull/320), [#321](https://github.com/dreamkinRU/drmLLMstudio/pull/321), [#322](https://github.com/dreamkinRU/drmLLMstudio/pull/322) |
| Процесс | Hybrid Studio **Phase 1 ACTIVE manually**. Пилот выполнен; фаза 2 не активирована и требует отдельного плана, инфраструктурного решения, credential/webhook настройки и явного ruleset approval. | [Hybrid Studio Pilot](docs/product/HYBRID_STUDIO_PILOT.md), [регламент](docs/engineering/DEVELOPMENT_REGULATION.md) |
| Очередь | В product/release очереди после triage один draft PR #318 с исправленными notes и зелёным CI; этот documentation checkpoint оформляется отдельно и не является release candidate. Открыты четыре Issues (#223/#159/#6/#2); `agent:ready` — **0**. #189 закрыт **COMPLETED**, #25 — **NOT PLANNED / SUPERSEDED**. Открытый Issue не является автоматическим назначением. | [Итог triage](https://github.com/dreamkinRU/drmLLMstudio/issues/223#issuecomment-8042255682), [PR #318](https://github.com/dreamkinRU/drmLLMstudio/pull/318) |

### Release train

| Release | Target SHA | Published UTC | Статус |
|---|---|---|---|
| [v0.1.15](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.15) | `d5dba83c33a668cc11bd7d2e28a3625540eaee92` | 2026-12-23 13:37:50 | Published, не Latest |
| [v0.1.16](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.16) | `f7dbf8281414810acaf78ec3ab16d63ea4c1aa0e` | 2026-12-23 17:01:28 | Published, не Latest |
| [v0.1.17](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.17) | `0ede5901c15b1ed253cf7b949dd1c07219782415` | 2026-12-24 12:38:44 | Published, не Latest |
| [v0.1.18](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.18) | `b9e752160bf4fb784482c0ff607b451ec7c1312b` | 2026-12-24 15:44:24 | **Latest Stable** |

Draft [PR #318](https://github.com/dreamkinRU/drmLLMstudio/pull/318) исправлен в существующей ветке: head `9266ae1476ddd3946265cc57a4f05fc2bb490971`, base `ca2afc07432c96cba86f02e76b94e4aff140512a`, изменён только `docs/releases/v0.1.17.md`. Notes разделяют четыре Stable assets и modular Preview channels; Fast `51640454986`, Production `51640454973` и CodeQL `51640446810` — **SUCCESS**. PR остаётся **draft** для owner review; опубликованный release description не изменялся.

### Открытые работы и необходимые решения

| Item | Текущее толкование | Следующий gate |
|---|---|---|
| [#2 Visual](https://github.com/dreamkinRU/drmLLMstudio/issues/2) | **OPEN как Visual umbrella.** Standalone SkinStudio влит, browser evidence 39/39 PASS, но это candidate, не approved baseline; native WebView2 и полная Visual-приёмка открыты. | Отдельная task card на native/reference comparison и оставшиеся registry items; текущий browser PASS не является финальным sign-off. |
| [#6 Shared CI](https://github.com/dreamkinRU/drmLLMstudio/issues/6) | **OPEN.** Exact-main HIT и изоляция двух PR доказаны; остались changed lock/profile, cold run без cache, CPU/Vulkan separation и полный cold/warm report. | Отдельная acceptance task card и независимый security/CI review; не закрывать epic только по cache HIT. |
| [#159 R1](https://github.com/dreamkinRU/drmLLMstudio/issues/159) | **OPEN / BLOCKED** для protected native trust/isolation/inference; локальный acceptance v0.1.18 не закрывает эти gates. | Реальные независимые Windows gates на одном SHA и отдельное решение о расширении scope. |
| [#223 Единая доска](https://github.com/dreamkinRU/drmLLMstudio/issues/223) | **OPEN** как координационный индекс; старые v3 comments сохранены как история, текущий triage зафиксирован отдельным checkpoint’ом. | Новые checkpoint’ы только по фактическим readback; без выдуманных фоновых исполнителей и автоматических назначений. |

### Закрытые на triage 2026-12-24

| Item | Disposition | Остаток / ограничение |
|---|---|---|
| [#189 Product First](https://github.com/dreamkinRU/drmLLMstudio/issues/189) | **COMPLETED** по решению владельца: локальный функциональный критерий подтверждён Windows acceptance v0.1.18. | Будущие защиты остаются в #159; закрытие не является protected acceptance. [Обоснование](https://github.com/dreamkinRU/drmLLMstudio/issues/189#issuecomment-8042004081). |
| [#25 Local-first Runtime](https://github.com/dreamkinRU/drmLLMstudio/issues/25) | **NOT PLANNED / SUPERSEDED** для старой autonomous orchestration roadmap. | Технические пакеты не объявлены выполненными; новые работы только через отдельные одобренные Issue. [Обоснование](https://github.com/dreamkinRU/drmLLMstudio/issues/25#issuecomment-8042004163). |

### Следующие действия

1. Владелец ревьюит draft #318 и текущий checkpoint, затем выбирает следующую продуктовую задачу; новых `agent:ready` назначений этот документ не создаёт, merge #318 отдельно не разрешён.
2. Для #2 или #6 PM сначала готовит отдельную одобренную task card; работы с пересекающимися путями не запускаются параллельно без согласования границ.
3. Hybrid Studio Phase 2 остаётся deferred до отдельного approved plan и фактической проверки инфраструктуры/credential/rights.
4. Следующий release требует отдельного PR с version bump и release notes, применимого CI, owner acceptance и явного разрешения на merge/publish.

---

## Исторический статус готовности релиза (запись 2026-12-23 11:15 UTC)

> Ниже начинается сохранённая история. Блок выше является актуальным checkpoint’ом.

## Статус готовности релиза (обновлено 2026-12-23 11:15 UTC)

**Текущий стабильный релиз:** `v0.1.14` (Latest, опубликован 2026-12-22T22:56:47Z, commit `421b7acc`).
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
- **CI-гейт (#297, `fba688d`):** убран path-фильтр у `pull_request` в Production — docs-only PR получают обязательный чек `desktop` автоматически, ручной `workflow_dispatch` больше не нужен; push-фильтр сохранён (docs-пуши в main не жгут Windows-раннер).
- **Release notes (#298, `4178eef`):** publish job берёт описание релиза из `docs/releases/vX.Y.Z.md`, если файл есть (конвенция: [docs/releases/README.md](docs/releases/README.md)); fallback на прежний текст сохранён.
- **Триаж issues (2026-12-23):** закрыты 16 устаревших — #224, #260, #245 (superseded) и #76–#101, #150, #165, #170 (оркестраторная эра, заменена DEVELOPMENT_REGULATION.md). Открыты 6: #159 (R1, вне scope), #6 (CI), #2 (Visual handoff), #223/#189 (процессные решения владельца), #25 (epic Local-first Runtime — на решение владельца). Открытых PR нет.
- **Handoff для следующих лидов:** актуальный checkpoint — [docs/engineering/LEAD_MASTER_HANDOFF.md](docs/engineering/LEAD_MASTER_HANDOFF.md), раздел «Checkpoint 2026-12-23».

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
