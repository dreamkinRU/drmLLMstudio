# Core — план реализации и приёмки

Статус: PROPOSED — декомпозиция, не выданные задания и не разрешение на реализацию. Согласованные способы работы: [DECISIONS](DECISIONS.md), спринты 9 и 10. Архитектуру не замораживать; существенные изменения согласовывать. Текущая проверенная база main: 71b0211da7e9df04b5c9840f24fef371d458d33e.

## Scope

First Console: минимальный Core, ручная регистрация известного GGUF, llama-cpp-2, отдельный worker, загрузка/выгрузка, persistent model, текст, отмена, adaptive streaming, история/checkpoints, generation profiles, базовый context builder, RAM/VRAM, TTFT/tokens/s и доказанная применимая безопасность. Разработка сквозным сценарием; fixtures не являются доказательством inference. Strata исследуется параллельно, не блокирует G3.

Reference Platform: Strata, затем mistral.rs, multi-format capabilities, Model Passport, deep discovery, catalog/download, verified engine packages, measured optimization, cross-engine acceptance. Production Platform: plugins, оба backend изоляции, независимый drmRecovery, security, updates, release acceptance. Обязательные меры защиты, проверки целостности и минимальная crash consistency должны появиться ДО соответствующей операции независимо от номера gate.

## Предлагаемый граф задач

| Gate | ID | Задача | Роль (не назначение исполнителя) | Зависимости |
|---|---|---|---|---|
| G0 | PREP-01 | Реестр решений и синхронизация документации | Core / PM | — |
| G0 | PREP-02 | Согласование Core / Visual | Core / Visual | PREP-01 |
| G0 | PREP-03 | Минимальные общие контракты | Contracts | PREP-01 |
| G0 | PREP-04 | Правила и критерии приёмки | QA / Security | PREP-01 |
| G1 | CORE-01 | Cargo Workspace и минимальный Runtime | Core | PREP-03 |
| G1 | CORE-02 | Structured Error Contract | Contracts / Core | PREP-03 |
| G1 | CORE-03 | SQLite и Storage Worker | Core | CORE-01, CORE-02 |
| G1 | CORE-04 | Typed Composition Root | Core | CORE-01–03 |
| G1 | CORE-05 | Базовый Policy Engine | Core | CORE-02 |
| G1 | CORE-06 | Hardware Discovery | Platform | PREP-03 |
| G1 | CORE-07 | Resource Reservation Contract | Core | CORE-06 |
| G1 | CORE-08 | Worker Supervisor | Core / Platform | CORE-04, CORE-05, CORE-07 |
| G2 | LLM-01 | Hybrid Framed Protocol | Contracts / Core | PREP-03, CORE-08 |
| G2 | LLM-02 | Адаптер llama-cpp-2 | Core | LLM-01 |
| G2 | LLM-03 | Ручная регистрация GGUF | Core | CORE-03, CORE-05, применимая изоляция |
| G2 | LLM-04 | Загрузка и выгрузка | Core | LLM-02, LLM-03 |
| G2 | LLM-05 | Генерация и отмена | Core | LLM-04 |
| G3 | CHAT-01 | Adaptive Streaming | Core | LLM-05 |
| G3 | CHAT-02 | Portable Conversation | Core | CORE-03, LLM-05 |
| G3 | CHAT-03 | Priority Context Builder | Core | CHAT-02 |
| G3 | CHAT-04 | Generation Profiles | Core | LLM-02, LLM-03 |
| G3 | CHAT-05 | Adaptive Checkpoints | Core | CHAT-01, CHAT-02 |
| G3 | VIS-INT-01 | Подключение консоли к Core | Visual / Contracts / Platform | CHAT-01–05, готовность UI |
| G3 | QA-01 | Приёмка первого чата | QA | VIS-INT-01 |
| G4 | RES-01 | Исследование Strata (старт параллельно G1–G2) | Core / Research | PREP-03 |
| G4 | ENG-01 | Интеграция Strata | Core | RES-01, LLM-01 |
| G4 | ENG-02 | Интеграция mistral.rs | Core | ENG-01 |
| G4 | MOD-01 | Deep System Discovery | Core | LLM-03 |
| G4 | MOD-02 | Universal Catalog Adapters | Core | MOD-01 |
| G4 | MOD-03 | Resumable Download Manager | Core | MOD-02, разрешённая сеть |
| G4 | ENG-03 | Verified Engine Packages | Core / Security | CORE-05 |
| G4 | QA-02 | Cross-Engine Acceptance | QA | ENG-01, ENG-02 |
| G5 | OPT-01 | Benchmark Lab | Core / QA | QA-01 |
| G5 | OPT-02 | Quality Regression Suite | QA | OPT-01 |
| G5 | OPT-03 | Measured Tensor Placement | Core | OPT-01, OPT-02 |
| G5 | OPT-04 | Resource Simulator | Core | OPT-03 |
| G5 | OPT-05 | Multi-Objective Optimization | Core | OPT-02–04 |
| G6* | SEC-01 | sandboxrs-windows | Security / Platform | CORE-08 |
| G6* | SEC-02 | Microsoft MXC | Security / Platform | SEC-01 |
| G6 | PLG-01 | Universal Plugin Platform | Core / Security | CORE-05, SEC-01 |
| G6 | REC-01 | Независимый drmRecovery | Core / Recovery | Recovery contracts |
| G6 | REL-01 | Controlled Updates | Platform / Security | REC-01 |
| G6 | QA-03 | Production Acceptance | QA | Все обязательные задачи релиза |

G6* — перенести раньше, если необходима OS-изоляция. Группировка по gates не задаёт строгий линейный порядок; граф укрупнённый, нужны точные карточки и проверка DAG. Не путать предложенные IDs задач с идентификаторами обязательных CORE/SEC правил. PM ещё не назначен. 

## Progressive Gates

| Gate | Требуемое доказательство |
|---|---|
| G0 | Актуальные согласованные решения, минимальные контракты, ownership, scope и критерии |
| G1 | Core запускается, SQLite/ошибки/ресурсы работают, fitness tests проходят |
| G2 | Реальная модель: загрузка, inference, отмена, выгрузка, применимая защита |
| G3 | Настоящий текстовый диалог через UI, streaming, история, реальные UI/inference измерения |
| G4 | Применимые общие тесты эталонных движков, честные capabilities |
| G5 | Сопоставимые native baselines, проверенные профили, ограничения качества |
| G6 | Все обязательные функции заявленного релиза, security/recovery/migration/release tests |

Все gates NOT RUN в новом ядре; G0 требует принятия документации и уточнения контрактов. Утверждение спринтов не равно прохождению gate.

## Контрактная карточка задачи

ID; цель; ответственный; разрешённые пути и исключения; ссылки на принятые решения/правила; зависимости; интерфейсы; критерии; команды проверок; артефакты доказательств; риски и rollback; статус; PR. Product Owner принимает продуктовые решения, PM распределяет задачи; Core/Visual/Platform/Contracts/Security/QA/CI работают в своих областях. Отдельная ветка/worktree, PR, независимые применимые проверки. Worktree не sandbox, CODEOWNERS не ограничивает запись. Никакого обхода required checks. Scope расширяется только после согласования. 

## Методика испытаний

Layered tests: unit, contract, architecture, integration, end-to-end, native hardware, security, recovery, load, quality. Быстрые обязательные проверки на PR; применимые тяжёлые — по scope и gate. Изменения CI требуют расширенного контроля. Windows/Tauri/WebView2 и GPU тестировать нативно, не заменять браузером или mock. Tiered Reference Suite: малая, средняя и крупная модель с зафиксированными ревизиями и параметрами; конкретные модели ещё не выбраны. Сравнение каждого движка с собственным native baseline. Измерять load cold/warm, TTFT, prefill/decode, p50/p95/p99 latency, RAM/VRAM, I/O, frame time, input latency, утечки, quality regression; отсутствующие метрики UNAVAILABLE. Пороги и статистические методики определить перед обязательной приёмкой.

Deterministic Fault Injection: отказ worker при загрузке, OOM RAM/VRAM, зависание GPU, отмена, разрыв IPC, дублирование команды, переполнение очереди, сбой Core/UI, SQLite transaction, disk full/unavailable, повреждённый артефакт, interrupted download/install, неверная подпись, отказ isolation, миграция, непригодная backup. Реальные тесты на временных данных, не интерактивный disaster simulator; тестовые hooks недоступны production. Validation + Targeted Fuzzing для парсеров/IPC/архивов/manifest. Verified Isolation Profiles: положительные/отрицательные тесты файловой, сетевой, процессной защиты, токена/Job/handles, GPU и актуальности доказательств; fail closed. Backup + Restore Verification на отдельном расположении. Verified Supply Chain: pinned deps, лицензии/advisories, SBOM, подписи и provenance; не обещать побитовую воспроизводимость.

Evidence: PASS/FAIL/NOT RUN/UNAVAILABLE, предложенные дополнительные PARTIAL/NOT APPLICABLE с обоснованием и STALE как отдельная актуальность. Прямые ссылки на commit, diff, test logs, окружение, версии, конфигурацию, baseline и фактические результаты; критическая безопасность независимо от агрегированного балла. Не изменять baseline ради зелёного теста. Независимые проверки критических изменений. 

## Открытые вопросы

Назначение PM; инструмент очереди; минимальная Windows; аппаратный паспорт и Windows/GPU runner; эталонные модели; версии зависимостей при реализации; точные required checks, технические права и merge policy; точные IPC/SQLite/TS-контракты; разрешение на реализацию отдельно от публикации документации. Спринт №11 утверждён; см. DECISIONS.md.

Backlog: SDK плагинов, LPAC, advanced permissions/security profiles, глубокая форензика, SSD-offload, persistent/distributed KV, multi-GPU, специализированные сборки по измерениям, drmAgentVisial. RAG/MCP/STT/TTS/мультимодальность не входят в минимальный текстовый чат. Не возвращать Smart Deduplication и обязательные тяжёлые VM.


## Уточнение MTS 0.2
Исторический граф выше сохраняется для аудита; актуальный проект графа — [TASKS](../product/TASKS.md). Early binary trust/isolation, REF-BASE, CHAT-06, G4-CLOSE, назначения и финальное принятие G0 уточнены. Не использовать старый граф как разрешение на запуск. Согласование и реализация pending.
