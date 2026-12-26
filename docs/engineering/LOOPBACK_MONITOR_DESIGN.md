# Loopback Monitor — проектирование безопасности (M0)

Статус: **APPROVED владельцем 2026-12-22** — реализация M1–M4 разрешена в рамках этого документа. Изменения объёма работ требуют нового решения владельца.

## 1. Цель и объём работ

Браузерный монитор локальной версии desktop: чтение состояния и остановка/отмена генерации. Канал — HTTP+JSON на `127.0.0.1`; страница и API отдаются самим desktop с одного origin.

Вне объёма работ: команды inference/load/generate/model-path, облако, удалённый доступ, любое управление кроме stop/cancel, запись состояний из браузера.

## 2. Модель угроз

| # | Угроза | Механизм | Защита |
|---|---|---|---|
| 1 | Чтение состояния с вредоносного сайта (CSRF): hardware, сессии и история чувствительны | Любая открытая вкладка может отправлять запросы на `127.0.0.1` | Токен аутентификации на **все** запросы, включая чтение; токен вшит в отдаваемую desktop-страницу (cross-origin сайт не может её прочитать без CORS); токен не в URL, не в журналах и не на диске; перегенерируется при перезапуске desktop |
| 2 | DNS rebinding: домен атакующего разрешается в `127.0.0.1` | Браузер отправляет запросы с `Host: attacker.example` | Список разрешённых `Host`/`Origin`: только `127.0.0.1:порт` и `localhost:порт`; остальное — 403 |
| 3 | CSRF на cancel | Cross-site запрос на отмену генерации | Cancel требует заголовок с токеном (custom header → preflight → без CORS cross-origin блокируется) и same-origin страницу; отмена идёт через policy-путь Core |
| 4 | Обход политики при cancel | Прямые команды ядру в обход grants | Cancel только через существующий policy-путь (deny-default, session-scoped grants, operation ID) — тот же код, что desktop IPC; список разрешённых команд: `status/hardware/performance/sessions/history/cancel`; `generate/load/model-path` отсутствуют (gate `assertNotIn`) |
| 5 | DoS/flood | Неограниченный поток запросов | Ограниченные очереди, ограничение частоты и таймауты — по образцу ограничений ядра |
| 6 | Утечка токена | Журналы, диск, URL | Токен только в памяти desktop и в теле отдаваемой страницы; срок жизни — на время запуска desktop |

## 3. План gates (вместе с реализацией, не после)

| Gate | Где | Что проверяет |
|---|---|---|
| G-MON-01 | source-invariant, `tools/engineering/test_loopback_monitor.py` | Привязка только к `127.0.0.1`/`localhost`; нет `0.0.0.0`/`::` |
| G-MON-02 | source-invariant | Токен аутентификации требуется на каждом `/api`-маршруте; bootstrap-страница `/` защищена списком разрешённых Host и отсутствием CORS — токен распределяется same-origin (уточнение формулировки при реализации M2, в рамках раздела 6) |
| G-MON-03 | source-invariant | Список разрешённых команд ровно `status/hardware/performance/sessions/history/cancel`; `assertNotIn` для `generate/load/inference` |
| G-MON-04 | source-invariant + unit | Cancel вызывает policy-engine; прямых вызовов worker/inference нет |
| G-MON-05 | source-invariant | Нет `Access-Control-Allow-Origin: *` |
| G-MON-06 | unit | Rebinding-запросы (чужой Host/Origin) получают 403 |

CI: шаг в `core-candidate.yml` (Fast) и включение в engineering unittest suite. Существующие gates не ослабляются: g3 source-invariant для `main.rs` остаётся зелёным — сервер находится в отдельном модуле, security-wiring `main.rs` не переносится.

## 4. Контрактные правки

- Шапка `drm-composition` «no external IPC gateway» будет дополнена при реализации (M2): исключение — аутентифицированный loopback monitor согласно этому документу. В этом PR правка не делается.
- Метрики только для чтения: `GET /api/performance` возвращает типизированный `PerformanceSnapshot` через `Command::PerformanceSnapshot` и `Action::ReadPerformance`; worker TTFT/decode/VRAM и свежий RAM Core не расширяют список разрешённых операций на запись или inference.
- `DECISIONS.md`: новая датированная секция со статусом PROPOSED (в этом PR).

## 5. Последовательность после утверждения владельцем

M1 контракт монитора → M2 loopback-канал → M3 страница-монитор (рендер по desktop-схеме palette) → M4 архив standalone web-lite (LLM-worker, cloud-шлюз, собственная схема, профили) со статусом «кандидат, не принят» по прецеденту #155; запись #273 про схемы дополняется: web-lite-схема уходит в архив, в main остаётся desktop-схема.

## 6. Открытые детали для ревью владельца

1. Порт: фиксированный default с fallback на эфемеральный; фактический адрес показывается в UI desktop.
2. Токен вшит в отдаваемую страницу (same-origin защита); альтернатива — ручной ввод пользователем. Предлагается вшитый вариант.
3. Срок жизни токена: на время запуска desktop; при перезапуске — новый.
