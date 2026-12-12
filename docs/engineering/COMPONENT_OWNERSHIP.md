# drmOwnership — карта ответственности компонентов

**Статус:** согласованный рабочий проект, опубликованный только в отдельном Draft PR; приобретает нормативную силу в общем дереве **после утверждённого merge**. Исходная проверка GitHub: 2026-12-12, main `4a66e87c38472de9a667c95db808829d8bda367f`. Пользователь разрешил оформить карту и контракты, но не разрешил объединять PR или изменять рабочие ветки.

## Правила владения

1. **Один основной владелец семантической границы**, даже когда несколько crates/PR используют её. Основной владелец отвечает за API, инварианты, регрессии и миграцию. Интегратор отвечает за совместимость и проверку сквозного сценария; он **не становится вторым владельцем**.
2. Product Owner и PM распределяют полномочия. Номера PR ниже — **временные маршруты работ**, не права на изменение веток и не утверждения о конкретных людях.
3. Перед изменением проверить *актуальные* GitHub PR/diff/base/head, затем файлы, вызовы и зависимости. Если оба PR меняют один контракт либо одинаковое поведение через разные файлы — зарегистрировать семантический конфликт.
4. **При конкурирующей реализации** запрещено без согласования переносить целый файл или изменять публичный контракт; готовить минимальный совместимый patch и регрессию. Выбирать реализацию только по инвариантам, данным и независимым gates.
5. Нельзя считать документ, PR-комментарий или зелёный unit-test доказательством реального Windows G3/E2E, production isolation либо разрешением релиза.
6. Временный реестр в [ACTIVE_WORKSTREAMS.json](ACTIVE_WORKSTREAMS.json) — снимок, а не live lock. Для каждого нового этапа его сверяют заново с GitHub.

## Предлагаемое разделение

| Семантический компонент / текущие файлы | Основной владелец реализации | Интегратор/потребитель | Граница и ограничение |
|---|---|---|---|
| P0, общие контракты, миграции и ранее согласованные регрессии; `crates/drm-storage`, P0 fragments `drm-composition` | #133 / `integration/p0-20261210` до передачи | #154, #158 | Не откатывать исправления P0; P0 не даёт разрешения генерации |
| DRMF wire v2, `GenerationGate`, `Session`, `IncomingChannels`, `OutgoingControl`, `ClosingControl`; `crates/drm-llm/src/{protocol,session}.rs` | #153 / `fix/rel-006-llm-session` до передачи в #154 | #158 | Один порядок `Generate` → `Cancel`; EOF/Join обязательны; #133 имеет конкурирующие изменения |
| `OwnedProcess`, `WorkerSupervisor`, процессный scope, ресурсы и retry; `crates/drm-runtime/src/worker.rs` | #153, согласование с P0 #133 | #154, #158, #160 | Из #153 код recovery уже перенесён в #158; сравнить с P0 reaper, выбрать один механизм, не объединять два бесконтрольно |
| Native/Windows trust, AppContainer, staged DLL/EXE identity, ACL rollback, actual OS Job; `tools/sandbox-compat` | #160 / `test/r1-native-acceptance-20261212` | #154, #158 | #158 `drm-platform/src/{trust,windows_acl}.rs` — кандидат узкой проверки файлов, не альтернативный production launcher |
| Авторизация/admission и ресурсные гарантии; P0 `drm-composition`, native `tools/llama-native/src/admission.rs` | Требует совместного решения #133, #154 и #160 | #158 | **НАЗНАЧЕНИЕ НЕ ЗАКРЫТО**: нет утверждённого API production launch permit/admission; запрет предполагать право запуска |
| Сквозной lifecycle `Generate/CancelGeneration`, `stream_epoch`, UI Stop и durable terminal `SQLite`; `crates/drm-contracts`, `drm-composition`, `apps/desktop` | #158 / `feature/end-to-end-cancellation-20261212` как сквозной интегратор | #153, #154, #160 | Дополнение, не копия Session/Launcher; cancellation intent ≠ scope exit/terminal; deny-default до позитивного E2E |
| Первая Console RC1, объединённый baseline, Tauri/native/UI интеграция, R1 handoff | #154 / `integration/first-console-rc1` | #158, #160 | Не смешивать integration-owned `main.rs` без пересмотра контрактов |
| CI gates, cache identity, метрики, provenance, регламенты и проверка pipeline; `.github/workflows`, `tools/engineering` | #157 / `engineering/ci-regulation-automation` | все PR | Не ослаблять gates и не обещать сокращение job-minutes без замеров |
| Общее соглашение об ownership и маршрутизации работ | Отдельный drmOwnership Draft PR; после утверждения — Product Owner/PM | все агенты | Указания не применяются автоматически в старых refs до явного чтения или merge |

Путь `AGENTS.md` также изменён в #154: при последующем объединении необходимо **сохранить обе части**, а не заменить документ целиком.

## Подтверждённые межветочные столкновения (файлы и семантика)

Сведения ниже получены из `fetch_pr_patch` на конкретных heads, указанных в [реестре](ACTIVE_WORKSTREAMS.json); diff каждого PR сравнивается **с его собственной базой**, а не с общим main. В #158 — 20 файлов. Общих с #153: **5/7** (protocol, session, worker, composition/lib, llm/lib); с #154: **6/35**; с #133: **6/75**; с #157: **2/63**; с #160: **0/30**, при этом логическая зона trust пересекается.

| ID | Суть | Задействованы | Диспозиция до интеграции |
|---|---|---|---|
| OWN-01 | P0 `drm-worker-reaper` (#133) и `drm-scope-recovery` (#153, импортировано в #158) — два разных lifetime/recovery-подхода | #133, #153, #154, #158 | Выбрать один механизм по exit/job-scope/resource retention тестам, не спаивать без ревью |
| OWN-02 | `Generate`/priority `Cancel`: #133 вводит `take_ready_cancel` и `GenerationGate`, #153/#158 writer queue + `ClosingControl`; race и причинный порядок требуют общей модели | #133, #153, #154, #158 | Согласовать wire order, capacity, epoch, acknowledge и late errors; четыре варианта описаны в CROSS_BRANCH_CONTRACTS.md |
| OWN-03 | #153 `Coordinator` + отдельные pipe joins, #154 развивает его, #158 имеет independent durable terminal, #133 — checkpoint/retry | #133, #153, #154, #158 | Одна финальная точка Reader/Writer/Scope exit → terminal SQLite |
| OWN-04 | #158 Windows ACL/locked handle и #160 native ACL transaction / FileIdInfo / staging — нет общего файла, но два candidate пути доверия | #158, #160 | Зафиксировать единый источник разрешения запуска. Сейчас ни один кандидат не считается автоматически production accepted |
| OWN-06 | Production admission: несовместимые предпосылки readiness и не назначенный владелец | #133, #154, #158, #160 | Разделить авторизацию, резервирование, native permit и lifecycle; назначение требует решения Owner/PM |
| OWN-05 | `apps/desktop/src-tauri/src/main.rs` пересекается с #133/#154/#157/#158; `build.rs` с #157/#158 | #133, #154, #157, #158 | Один интеграционный пакет с обязательными проверками UI/TS/native и provenance |

## Шаг 0 — обязательная последовательность для внешних агентов

**До редактирования:** (1) прочитать `AGENTS.md`, действующий регламент и ownership; (2) получить реальные head/base/merge-base для своей ветки, main и затронутых активных PR; (3) получить актуальные changed paths и существенные diff; (4) перечислить владельцев файлов **и инвариантов**, затем выбрать независимую работу или согласованный контракт; (5) записать решение о конфликте и test plan до публикации; (6) применить атомарный `expected_sha`, `force=false` там, где он требуется. Не править чужой PR, `main`, grants, release или gates без отдельного разрешения.

**Критический конфликт** (trust/admission, wire compatibility, worker ownership, terminal DB): остановить конфликтующую часть, продолжать непересекающиеся тесты/документацию; уведомить Product Owner/PM с фактическим diff, вариантами и impact. Разрешение только на разработку своей ветки не является разрешением на изменение соседней. Согласование может быть отдельным issue/PR/review, но не подразумевает автоматическое согласие другого чата.

## Проверка и статус

Проверка документального пакета: JSON parse, ссылки, отсутствие расширения полномочий, неизменность main и других refs. Автоматический блокирующий CI ownership guard — **NOT IMPLEMENTED**, это отдельный этап. Документальный ownership-пакет не закрывает G0–G6, CHAT-06, SEC-01, TRUST-01.

## Повторное ревью 2026-12-12

Все шесть head/base пар повторно подтверждены. SHA базы PR не следует считать текущей вершиной base ref или merge-base: #133 сообщает base SHA `2549308f`, тогда как main `4a66e87c`. Перед интеграцией проверять ancestry отдельно. Идентификаторы OWN-01–OWN-06 едины для обоих документов и JSON. Это ревью автора регламента по исходникам, не независимое acceptance другого исполнителя.
