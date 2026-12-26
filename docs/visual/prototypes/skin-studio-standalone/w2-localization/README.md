# Skin Studio W2 — локализация и DnD revalidation

**Статус: browser evidence PASS; физическая Windows 10 + WebView2 + RX 7800 XT — UNAVAILABLE.** Двадцать реальных screenshot до/после, не макеты и не утверждённый baseline. Они не закрывают [физическую приёмку](../../../SKIN_STUDIO_ACCEPTANCE.md) и issue #344.

## Revisions и окружение

- **Before:** `6bf024bb4d340a4077c354cf60dc239a0e1f44f6` — фактический base этого PR после синхронизации с актуальным `main`, включает merged #348, #351 и #352.
- **After:** рабочее дерево этого PR; exact Head SHA и CI links указаны в описании PR.
- Chromium `141.0.7390.37`, Playwright `1.56.0`, locale `ru-RU`, Linux sandbox, loopback `127.0.0.1`.
- Standalone viewport `1440×1400`; Desktop localization captures `1440×1000`, device scale factor `1`.
- Before standalone: `55/55` PASS. After standalone: `60/60` PASS, `0 page errors`.
- Desktop React fixture до и после: PASS. Render Monitor после изменений: PASS. Полный `npm run build`, TypeScript и Visual/plugin unit gates: PASS.

## Что изменено

- Переведены видимые подписи standalone Skin Studio и вкладок Visual Settings: appearance, advanced editor, layout, behavior, notifications, accessibility и configuration.
- Локализованы описания профилей, типы правил, fix-тексты и сообщения аудита. ID правил, enum `INFO/SUGGESTION/WARNING/ERROR/CRITICAL`, имена профилей, названия продуктов, шрифтов и технические сокращения намеренно сохранены.
- Native file input заменён на доступный `FilePicker` с русской подписью. Input остаётся keyboard-focusable, а `focus-within` показывает outline; это проверено отдельным regression-сценарием.
- Продуктовая логика DnD не менялась. Повторно подтверждены reorder, Escape, blur, outside drop, computed `skin-studio-drop-pulse` и `prefers-reduced-motion`.
- Performance, Roadmap и другие домены приложения в эту локализацию не входили.

## Скриншоты до/после

| Экран | Before | After | Результат |
|---|---|---|---|
| Standalone Skin Studio | [PNG](before-01-studio.png) | [PNG](after-01-studio.png) | Русские шрифты, описания профилей, preview, Rule Editor и «Импорт .drmskin» вместо Choose File. |
| Аудит и Rule Editor | [PNG](before-02-rule-editor.png) | [PNG](after-02-rule-editor.png) | Русские tier, fix-тексты и сообщения `текст / фон`, `текст / поверхность`; ID и severity сохранены. |
| DnD drop-target | [PNG](before-03-dnd.png) | [PNG](after-03-dnd.png) | Подсветка цели и приглушение источника сохранены; подсказка про Escape и зону вставки переведена. |
| Desktop · внешний вид | [PNG](before-desktop-appearance.png) | [PNG](after-desktop-appearance.png) | Локализованы описания профилей, `Готово` и `Среда выполнения`. |
| Desktop · расширенный редактор | [PNG](before-desktop-advanced.png) | [PNG](after-desktop-advanced.png) | Русские заголовки, названия цветов, групп и элементов. |
| Desktop · раскладка | [PNG](before-desktop-layout.png) | [PNG](after-desktop-layout.png) | «Компоновщик рабочего пространства», русские профили и DnD-подсказка. |
| Desktop · поведение | [PNG](before-desktop-behavior.png) | [PNG](after-desktop-behavior.png) | Заголовок «Поведение рабочего пространства». |
| Desktop · уведомления | [PNG](before-desktop-notifications.png) | [PNG](after-desktop-notifications.png) | «Политика уведомлений»; enum уровней оставлен без изменения. |
| Desktop · доступность | [PNG](before-desktop-accessibility.png) | [PNG](after-desktop-accessibility.png) | «Визуальный аудитор · валидатор правил» и локализованный Rule Editor. |
| Desktop · конфигурация | [PNG](before-desktop-configuration.png) | [PNG](after-desktop-configuration.png) | «Менеджер конфигурации», визуальный снимок и кнопка «Выберите файл». |

Для Desktop base применена та же последовательность переключения `nav.tabs`, которая теперь сохранена в [desktop-browser.py](../../../../../packages/visual/tests/desktop-browser.py). Standalone-снимки создаются [skin-studio-browser.py](../../../../../packages/visual/tests/skin-studio-browser.py). Это browser fixture, не native Tauri/WebView2 и не реальная GPU-телеметрия.

## Воспроизведение проведённого browser-прогона

Команды записывают использованный Linux/Chromium-процесс; это не инструкция по установке runtime на Windows 10:

```sh
cd apps/desktop
npm ci --prefer-offline
npm run build
cd ../..
DRM_VISUAL_EVIDENCE=/tmp/skin-after python3 packages/visual/tests/skin-studio-browser.py
DRM_VISUAL_EVIDENCE=/tmp/desktop-after python3 packages/visual/tests/desktop-browser.py
DRM_VISUAL_EVIDENCE=/tmp/render-after python3 packages/visual/tests/render-monitor-browser.py
```

## Открытый физический gate

На целевом ПК ещё необходимо выполнить все строки [SKIN_STUDIO_ACCEPTANCE.md](../../../SKIN_STUDIO_ACCEPTANCE.md), включая LOC-01, DND-01…04 и GPU-01, и приложить собственные Windows/WebView2-снимки. Текущие Chromium-результаты нельзя записывать как физический PASS.
