# Monitor (бывший Web Lite)

Standalone-версия web-lite (браузерный LLM через transformers.js, cloud-шлюз для облачных провайдеров, собственная схема конфига и profили в `localStorage`) **заархивирована**: статус «кандидат, не принят», код сохранён в ветке `archive/web-lite-standalone-2026-12` и может быть возобновлён. Решение владельца, 2026-12-22.

Теперь здесь живёт только **`monitor.html`** — страница браузерного монитора локальной версии desktop:

- Desktop отдаёт страницу и JSON API на `127.0.0.1` (порт по умолчанию `47823`, при занятости — эпемеральный; адрес печатается в консоль desktop при запуске).
- Токен сессии вшит в отдаваемую страницу; все `/api`-запросы требуют заголовок `X-Monitor-Token`. Host/Origin allowlist защищает от DNS rebinding; CORS-заголовков нет.
- Маршруты: `GET /api/status`, `/api/hardware`, `/api/performance`, `/api/sessions`, `/api/history?session&limit&after`, `POST /api/cancel`. Отмена идёт только через существующий policy-путь Core (`Host::cancel_generation`).
- Отображение использует desktop-палитру (industrial defaults из `packages/visual/runtime.mjs`); живое зеркалирование активного скина desktop — follow-up.

Дизайн, threat model и gates G-MON-01..06: [docs/engineering/LOOPBACK_MONITOR_DESIGN.md](../../docs/engineering/LOOPBACK_MONITOR_DESIGN.md). Реализация канала: `apps/desktop/src-tauri/src/monitor.rs`.
