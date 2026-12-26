# Standalone SkinStudio — browser acceptance evidence (candidate, not a baseline)

Статус: **кандидат в эталон, не утверждённый baseline**. Скриншоты — реальные
снимки headless Chromium, а не эталонные изображения; утверждение baseline —
отдельное решение владельца. Не является native WebView2/Tauri-приёмкой.

## Before/after PR #348

[Набор before/after для этого evidence](pr-348/README.md): точные base/product SHA, восемь реальных PNG до/после и `55/55` browser checks, включая computed DnD animation, blur и reduced motion. Физическая Windows/WebView2/RX 7800 XT приёмка остаётся отдельной и не закрыта.

## W2 localization и DnD revalidation

[Набор W2](w2-localization/README.md): 20 реальных screenshot до/после для standalone и затронутых вкладок Desktop, `60/60` standalone checks, доступный русскоязычный FilePicker и повторная проверка DnD. Физическая приёмка остаётся открытой.

## Что проверялось

Тестируемое дерево: `bd04a943` — head PR #305 «Integrate Preview pipeline and
standalone Skin Studio with persisted host state» (включает #301/#302/#303).
Ветка с этим evidence **не меняет продуктовый код**: дефектов в сценариях
приёмки не выявлено, добавлен только воспроизводимый regression-тест
`packages/visual/tests/skin-studio-browser.py` и эти снимки.

## Окружение

- Chromium 141.0.7390.37 headless (Playwright 1.56.0, Python 3.12), Linux sandbox
- Viewport 1440×1400, device_scale_factor 1; раздача `apps/desktop/dist-skin`
  по loopback HTTP (127.0.0.1); без Tauri, Core, модели и сети
- Дата прогона: 2026-12-23; результат: **39/39 проверок PASS, 0 page errors**

## Воспроизведение

```sh
cd apps/desktop && npm ci && npm run skin:build
python3 packages/visual/tests/skin-studio-browser.py
# скриншоты: DRM_VISUAL_EVIDENCE=<dir> (по умолчанию — эта папка)
# системный Chrome: CHROMIUM_PATH=$(command -v google-chrome)
```

## Сценарии и снимки

| Файл | Сценарий |
|---|---|
| `01-boot.png` | Чистый старт с пустым storage: заводская тема, host label синхронизирован |
| `02-apply.png` | Apply: активная тема, host label и localStorage обновлены (`drmskinstudio v1`) |
| `03-audit-gate.png` | Импорт низкоконтрастной темы → Apply заблокирован аудитом (CRITICAL), активная тема не изменена |
| `04-restore.png` | Restore: возврат previous known-good, host label синхронизирован, персист обновлён |
| `05-versions.png` | Именованные версии: сохранение, список, duplicate guard, загрузка только в черновик, удаление, персист |
| `06-reload.png` | Reload: активная конфигурация, версии и раскладка восстановлены из storage; Restore disabled (rollback сессионный) |
| `07-invalid-storage.png` | Invalid storage fallback: corrupt/foreign/schema-invalid/audit-failing payloads → заводские настройки без ошибок |

Дополнительно без отдельных снимков: Cancel (черновик откатывается, active и
storage не меняются), idempotent Apply без правок, «Заводская тема» + Apply,
экспорт `theme.drmskin` (download), переупорядочивание панелей с персистом
после Apply, mixed stored versions (невалидные записи пропускаются, валидные
сохраняются).

## Ограничения

- Headless Chromium на Linux ≠ Windows WebView2; нативная приёмка отдельна.
- Rollback (Откатить) сессионный: после reload история отката не восстанавливается
  (кнопка disabled) — задокументированное поведение, не дефект.
- Кросс-вкладочная синхронизация storage не реализована (host читает storage при
  монтировании); при необходимости — отдельная задача.
