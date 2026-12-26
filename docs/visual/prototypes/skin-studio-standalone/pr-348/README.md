# Skin Studio PR #348 — доказательства до/после

**Статус: браузерные доказательства PASS; физическая Windows/WebView2/RX 7800 XT — UNAVAILABLE.** Это реальные снимки headless Chromium, а не макеты и не утверждённый визуальный эталон. Они не закрывают [физическую приёмку](../../../SKIN_STUDIO_ACCEPTANCE.md) и issue #344.

## Точные ревизии

- **До:** `fe4852bc89dc00c4fbc6fb9a6e8c07b1c45f2b68` — база [PR #348](https://github.com/dreamkinRU/drmLLMstudio/pull/348).
- **Продукт после:** `e91441f1d787b6a3db8fb89ec3f6319b939682c4` — `main`, использованный для повторной сборки и снимков. Visual-файлы Skin Studio в нём совпадают с объединённым head `4b4087aaee09a518386d970eb97a7051ba0c37e4`; последующие изменения относятся к Core/Platform.
- **Расширение проверок:** вычисляемая анимация, blur и reduced motion добавлены этим PR; его точный Head и новые ссылки CI указаны в описании PR.

## Окружение и фактические результаты

- Linux-песочница, Chromium `141.0.7390.37`, Playwright `1.56.0`, viewport `1440×1400`, коэффициент масштабирования устройства `1`.
- Автономный пакет раздавался только на `127.0.0.1`; Tauri, Core, модель и внешний backend не запускались.
- До: `39/39` проверок PASS, `0 page errors`.
- После: `55/55` проверок PASS, `0 page errors`.
- Дополнительно подтверждены вычисляемое `animation-name: skin-studio-drop-pulse`, отмена без изменения порядка после `blur`, а при `prefers-reduced-motion: reduce` — `animation-name: none` и нулевые `transition-duration`.

Команды ниже описывают проведённый Linux/Chromium-прогон; это не инструкция по установке чего-либо на Windows 10:

```sh
cd apps/desktop
npm ci --prefer-offline
npm run skin:build
DRM_VISUAL_EVIDENCE=/tmp/skin-evidence python3 packages/visual/tests/skin-studio-browser.py
```

Тест: [packages/visual/tests/skin-studio-browser.py](../../../../../packages/visual/tests/skin-studio-browser.py).

## Скриншоты до/после

| Изменение UI | До | После | Что видно |
|---|---|---|---|
| Встроенные профили | [PNG](before-01-profiles.png) | [PNG](after-01-profiles.png) | До — нет галереи; после — Industrial Glass, Semantic Minimalism, Cyber Grid, Terminal Classic и Rule Editor. |
| Сохранённые профили | [PNG](before-02-saved-profiles.png) | [PNG](after-02-saved-profiles.png) | До — только «В черновик» и «Удалить»; после добавлено явное «Переключить» с повторным аудитом. |
| Rule Editor | [PNG](before-03-rule-editor.png) | [PNG](after-03-rule-editor.png) | До — нет Rule Editor; после — реестр, результаты CRITICAL и сообщение о блокировке кнопки «Применить» внизу. |
| Полировка DnD | [PNG](before-04-dnd.png) | [PNG](after-04-dnd.png) | До — статические строки без цели переноса; после — источник «Ресурсы» приглушён, у цели «Система» есть контур принятия, показана подсказка об отмене или отпускании вне цели. |

Для DnD-пары использованы одинаковые исходные строки: источник `rows[1]` («Ресурсы»), цель `rows[2]` («Система»), «Плавные переходы» включены. До: `data-dragging` отсутствует, целей переноса `0`. После: `data-dragging="panel"`, целей переноса `2` (строка редактора и карточка предпросмотра). Снимок после создаётся самим regression-тестом как `08-dnd-drop-target.png`; статический снимок не служит единственным доказательством анимации — вычисленный стиль проверен отдельно.

## CI объединённого продуктового PR

Для product head `4b4087aaee09a518386d970eb97a7051ba0c37e4` уже успешны:

- [Scope](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51946732974)
- [Fast](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51946733054)
- [Production](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51946732922)

Новые runs для этого evidence PR указываются в его описании. Локальный автономный прогон и GitHub `visual-browser.yml` — разные проверки; одна не подменяет другую.

## Открытые ограничения

- Запуск и проход экранов на физическом Windows 10 + WebView2 не выполнены.
- Финальная приёмка на физическом RX 7800 XT не выполнена; демонстрационные значения в предпросмотре не являются телеметрией.
- Статические снимки не доказывают плавность анимации на целевом оборудовании; для этого нужен ручной сценарий DND-04.
- Эталон отдельно не утверждался и не обновлялся ради зелёного теста.
