# AGENTS.md — drmLLMstudio

Стартовое предложение внешнего Visual-исполнителя для согласования владельцем и PM. Не инструкции внутренних агентов приложения и не источник технических полномочий.

- Разработка с нуля: не наследовать чужой код, CI, зависимости, версии и обязательства. Читайте [ROADMAP](ROADMAP.md), [DECISIONS](docs/DECISIONS.md), [WORKFLOW](docs/product/WORKFLOW.md), профильный AGENTS.md.
- Product Owner принимает продуктовые решения, Product Manager распределяет задания, области, приоритеты, зависимости и критерии приёмки. Не расширять scope самостоятельно.
- При существенных альтернативах задавать вопрос, показывать варианты, пользу, риски, нагрузку и рекомендацию до выбора. Не спрашивать повторно уже утверждённое. Предложения явно отличать от решений.
- Временная ветка на задачу, отдельный worktree где доступен, проверка текущей базы и пересечений PR. Не перезаписывать работу других.
- Защищённые ветки, PR, независимые проверки по scope; не обходить гейты и не менять их для собственного допуска. Технические разрешения отдельно.
- Только реальные доказательства, PASS / FAIL / UNAVAILABLE / NOT RUN различать. Всегда прямые гиперссылки на PR, файлы, коммиты, проверки и другие не показанные в ответе результаты.
- Общий Decision Assistant Pattern: проблема, объяснение, варианты, сравнение, выбор, проверка, возможный откат.
- Внутренние агенты имеют собственные профили, инструкции и политики. Не загружать AGENTS.md автоматически как их системный профиль. При отдельно разрешённой разработке соблюдать правила целевого репозитория без расширения прав.

Visual: [packages/visual/AGENTS.md](packages/visual/AGENTS.md). Другие области описываются их владельцами. Конкретные назначения, настройки GitHub и способ merge согласуются отдельно.

## Действующий инженерный регламент

[Регламент разработки drmLLMstudio](docs/engineering/DEVELOPMENT_REGULATION.md) определяет обязательный инженерный цикл и заменяет прежние предложения о координации внешних исполнителей через MASTER/WORKER. Продуктовые полномочия, профильные ограничения и независимые acceptance gates сохраняются. Не делегировать работу внешним агентам или ПК без отдельного разрешения владельца.

## R1 / First Console — обязательная передача знаний

Перед изменением trust, native runtime, AppContainer, Windows ACL, sandbox-compat, DRM/DRMF, inference либо release readiness обязательно прочитать [R1 agent handoff](docs/engineering/R1_AGENT_HANDOFF.md), [R1 evidence ledger](docs/engineering/R1_EVIDENCE_LEDGER.md) и [R1 native acceptance plan](docs/engineering/R1_NATIVE_ACCEPTANCE_PLAN.md). R1 остаётся **BLOCKED** до фактической независимой Windows-приёмки. Не считать локальные Python/source-invariant PASS доказательством SEC-01/TRUST-01. После каждого фактического изменения обновлять документы, ссылки на commit/run/job/log и не закрывать незавершённые gates. Эти документы — доказательства R1, а не текущая очередь; актуальное состояние запрашивается через [STATE_SOURCE](docs/engineering/STATE_SOURCE.md). Они не предоставляют новых прав на merge, изменения защищённых веток или выпуск.


## Task classes and authoritative state

Перед выбором задачи запросить актуальные `main`, open PR/issues и runs по [STATE_SOURCE](docs/engineering/STATE_SOURCE.md). GitHub является единственным авторитетным текущим состоянием; статические handoff и checkpoint являются историей и не назначают работу. Не создавать новый «актуальный» checkpoint для каждого коммита.

- **Lightweight:** docs-only или PR с label `small`, если classifier не нашёл sensitive paths. Достаточны `Scope / Route`, diff/static/targeted checks и применимое ревью. Полные Fast/Production и checkpoint на каждый коммит не требуются.
- **Standard:** обычные code changes вне lightweight route. Выполнить применимые Fast/targeted checks и ревью; существующие full-route Production gates сохраняются, но расширенный Strict evidence packet не требуется. Для мелкой правки без полного CI заранее получить Lightweight route через classifier и label `small`.
- **Strict:** release или security changes. Сохраняются полный Definition of Done, independent review, exact-head evidence, owner acceptance и применимые physical/native gates. Label `small` не может понизить этот класс.

Classifier `tools/engineering/scope_gate.py` fail-closed при неизвестном diff. CI automation, native runtime, trust/security, release files, contracts, lockfiles и engineering automation всегда остаются вне lightweight route.


## Product First 2.0

Для standard и strict задач объединять совместимые изменения в один полезный пакет, не отправлять микрокоммиты ради статуса и не запускать повторно одинаковые проверки на том же SHA без новой причины. Для lightweight задач действует короткий цикл из STATE_SOURCE. Не пересобирать неизменённый native worker без причины; сохранять cache identity. Portable only, действующие security gates и CAS сохраняются.


## Главная продуктовая цель — обновление одной кнопкой

Пользователь не должен скачивать новый Portable ZIP на каждую правку. Стабильный Release публикует отдельные файлы и SHA256SUMS.txt; updater сравнивает локальные SHA-256 и загружает/заменяет только изменившиеся файлы. Полный архив — лишь необязательная первая установка или совместимость старых релизов. Приёмка: сетевой объём и список загруженных файлов, неизменный Worker, автоматический перезапуск, сохранённая SQLite. Не подменять готовность кнопки успешной сборкой CI. Не публиковать Draft кандидаты как стабильные релизы.
