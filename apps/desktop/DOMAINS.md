# Границы изменений Desktop · первая волна

Исходный Preview [4bdcf25](https://github.com/dreamkinRU/drmLLMstudio/pull/193). Публичные вызовы, команды IPC, отображение и формат Desktop v1 сохранены. Выделение функций не меняет механизм выпуска EXE.

| Область | Файл относительно src | Что менять здесь |
|---|---|---|
| Диагностика | platform/diagnostics.ts | Типы и адаптеры read_status и read_hardware |
| Локальные предпочтения | platform/preferences.ts | Чтение и запись, отказ хранилища |
| Обновления | platform/updates.ts | Подпись обновления и размер, без запуска установки |
| Модель | models/plan.ts | Оценка размещения, фильтр путей, типы настроек |
| Продолжение ответа | chat/continuation.ts | Бюджет UTF-8 и построение запроса |
| Ответ | chat/Reply.tsx | Отображение Markdown, формул и рассуждений |
| Показатели | visual/metrics.tsx | Panel и Metric |
| Оборудование | visual/hardware.tsx | Единицы, доля RAM, паспорт |
| Оформление | ../../../packages/visual/skin/engine.mjs от src | Схема, контраст, пресеты без React и IPC |

Владение main.tsx остаётся у интегратора. Пока там сохраняются состояние чата, подписки, набор команд и оркестрация. Следующие участки для выделения — сессии, каталог и поток, каждый со своим контрактным тестом. Перенос configure_local_inference и generate_local потребует одновременного изменения проверки tools/engineering/test_desktop_ipc_contract.py. Не обходить её.

Из корня выполнить node --test packages/visual/tests/*.test.mjs и python tools/engineering/test_desktop_ipc_contract.py. В apps/desktop выполнить npm ci и npm run build. Затем из корня выполнить python packages/visual/tests/desktop-browser.py и python packages/visual/tests/render-monitor-browser.py с Chromium и Playwright. Браузерные фикстуры не подтверждают нативный запуск.
