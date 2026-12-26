# Loopback Monitor — security design (M0)

Статус: **APPROVED владельцем 2026-12-22** — реализация M1–M4 разрешена в рамках этого документа. Изменения scope требуют нового решения владельца.

## 1. Цель и scope

Браузер-монитор локальной версии desktop: чтение состояния + stop/cancel генерации. Канал — HTTP+JSON на `127.0.0.1`; страница и API отдаются самим desktop с одного origin.

Вне scope: inference/load/generate/model-path команды, облако, удалённый доступ, любое управление кроме stop/cancel, запись состояний из браузера.

## 2. Threat model

| # | Угроза | Механизм | Защита |
|---|---|---|---|
| 1 | Чтение состояния с вредоносного сайта (CSRF): hardware, сессии, история чувствительны | Любая открытая вкладка может слать запросы на `127.0.0.1` | Auth-токен на **все** запросы, включая чтение; токен вшит в отдаваемую desktop страницу (cross-origin сайт не может её прочитать без CORS); токен не в URL, не в логах, не на диске; перегенерируется при перезапуске desktop |
| 2 | DNS rebinding: домен атакующего резолвится в `127.0.0.1` | Браузер шлёт запросы с `Host: attacker.example` | Allowlist `Host`/`Origin`: только `127.0.0.1:порт` и `localhost:порт`; остальное — 403 |
| 3 | CSRF на cancel | Cross-site запрос на отмену генерации | Cancel требует заголовок с токеном (custom header → preflight → без CORS cross-origin блокируется) + same-origin страница; отмена идёт через policy-путь Core |
| 4 | Обход политики при cancel | Прямые команды ядру минуя grants | Cancel только через существующий policy-путь (deny-default, session-scoped grants, operation ID) — тот же код, что desktop IPC; allowlist команд: `status/hardware/performance/sessions/history/cancel`; `generate/load/model-path` отсутствуют (gate `assertNotIn`) |
| 5 | DoS/flood | Неограниченный поток запросов | Bounded queues, rate limit, таймауты — по образцу bounded-констрейнтов ядра |
| 6 | Утечка токена | Логи, диск, URL | Токен только в памяти desktop и в теле отдаваемой страницы; срок жизни — на время запуска desktop |

## 3. План gates (вместе с реализацией, не после)

| Gate | Где | Что проверяет |
|---|---|---|
| G-MON-01 | source-invariant, `tools/engineering/test_loopback_monitor.py` | Bind только `127.0.0.1`/`localhost`; нет `0.0.0.0`/`::` |
| G-MON-02 | source-invariant | Auth-токен требуется на каждом `/api`-маршруте; bootstrap-страница `/` защищена Host-allowlist и отсутствием CORS — токен распределяется same-origin (уточнение формулировки при реализации M2, в рамках раздела 6) |
| G-MON-03 | source-invariant | Allowlist команд ровно `status/hardware/performance/sessions/history/cancel`; `assertNotIn` для `generate/load/inference` |
| G-MON-04 | source-invariant + unit | Cancel вызывает policy-engine; нет прямых вызовов worker/inference |
| G-MON-05 | source-invariant | Нет `Access-Control-Allow-Origin: *` |
| G-MON-06 | unit | Rebinding-запросы (чужой Host/Origin) получают 403 |

CI: шаг в `core-candidate.yml` (Fast) + включение в engineering unittest suite. Существующие gates не ослабляются: g3 source-invariant на `main.rs` остаётся зелёным — сервер живёт в отдельном модуле, security-wiring `main.rs` не переезжает.

## 4. Контрактные правки

- Шапка `drm-composition` «no external IPC gateway» будет дополнена при реализации (M2): исключение — authenticated loopback monitor per этому документу. В этом PR правка не делается.
- Read-only metrics: `GET /api/performance` возвращает типизированный `PerformanceSnapshot` через `Command::PerformanceSnapshot` и `Action::ReadPerformance`; worker TTFT/decode/VRAM и свежий RAM Core не расширяют allowlist на запись или inference.
- `DECISIONS.md`: новая датированная секция со статусом PROPOSED (в этом PR).

## 5. Последовательность после утверждения владельцем

M1 контракт монитора → M2 loopback-канал → M3 страница-монитор (рендер по desktop-схеме palette) → M4 архив standalone web-lite (LLM-worker, cloud-шлюз, своя схема, профили) со статусом «кандидат, не принят» по прецеденту #155; запись #273 про схемы дополняется: web-lite-схема уходит в архив, в main остаётся desktop-схема.

## 6. Открытые детали для ревью владельца

1. Порт: фиксированный default с fallback на эпемеральный; фактический адрес показывается в UI desktop.
2. Токен вшит в отдаваемую страницу (same-origin защита) — альтернатива: ручной ввод пользователем. Предлагается вшитый.
3. Срок жизни токена: на время запуска desktop; при перезапуске — новый.
