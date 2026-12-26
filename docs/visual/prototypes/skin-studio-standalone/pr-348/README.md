# Skin Studio PR #348 — before/after evidence

**Статус: browser evidence PASS; physical Windows/WebView2/RX 7800 XT — UNAVAILABLE.** Это реальные снимки headless Chromium, не макеты и не утверждённый visual baseline. Они не закрывают [физическую приёмку](../../../SKIN_STUDIO_ACCEPTANCE.md) и issue #344.

## Точные revisions

- **Before:** `fe4852bc89dc00c4fbc6fb9a6e8c07b1c45f2b68` — base [PR #348](https://github.com/dreamkinRU/drmLLMstudio/pull/348).
- **Product after:** `e91441f1d787b6a3db8fb89ec3f6319b939682c4` — `main`, использованный для повторной сборки и снимков. Visual-файлы Skin Studio в нём совпадают с merged head `4b4087aaee09a518386d970eb97a7051ba0c37e4`; последующие изменения относятся к Core/Platform.
- **Evidence test extension:** проверки computed animation, blur и reduced motion добавлены этим PR; его exact Head и новые CI links указаны в описании PR.

## Окружение и фактические результаты

- Linux sandbox, Chromium `141.0.7390.37`, Playwright `1.56.0`, viewport `1440×1400`, device scale factor `1`.
- Standalone bundle раздавался только на `127.0.0.1`; Tauri, Core, модель и внешний backend не запускались.
- Before: `39/39` проверок PASS, `0 page errors`.
- After: `55/55` проверок PASS, `0 page errors`.
- Дополнительно подтверждены computed `animation-name: skin-studio-drop-pulse`, отмена без переупорядочивания после `blur`, а при `prefers-reduced-motion: reduce` — `animation-name: none` и нулевые `transition-duration`.

Команды ниже описывают проведённый Linux/Chromium-прогон; это не инструкция по установке чего-либо на Windows 10:

```sh
cd apps/desktop
npm ci --prefer-offline
npm run skin:build
DRM_VISUAL_EVIDENCE=/tmp/skin-evidence python3 packages/visual/tests/skin-studio-browser.py
```

Тест: [packages/visual/tests/skin-studio-browser.py](../../../../../packages/visual/tests/skin-studio-browser.py).

## Скриншоты до/после

| UI-изменение | Before | After | Что видно |
|---|---|---|---|
| Встроенные профили | [PNG](before-01-profiles.png) | [PNG](after-01-profiles.png) | До — нет галереи; после — Industrial Glass, Semantic Minimalism, Cyber Grid, Terminal Classic и Rule Editor. |
| Сохранённые профили | [PNG](before-02-saved-profiles.png) | [PNG](after-02-saved-profiles.png) | До — только «В черновик» и «Удалить»; после добавлено явное «Переключить» с повторным аудитом. |
| Rule Editor | [PNG](before-03-rule-editor.png) | [PNG](after-03-rule-editor.png) | До — нет Rule Editor; после — реестр, CRITICAL findings и сообщение о блокировке Apply внизу. |
| DnD polish | [PNG](before-04-dnd.png) | [PNG](after-04-dnd.png) | До — статические строки без drop-target; после — источник «Ресурсы» приглушён, цель «Система» имеет drop-outline, показана отмена/outside-подсказка. |

Для DnD-пары использованы одинаковые исходные строки: source `rows[1]` («Ресурсы»), target `rows[2]` («Система»), «Плавные переходы» включены. Before: `data-dragging` отсутствует, drop-targets `0`. After: `data-dragging="panel"`, drop-targets `2` (строка редактора и карточка preview). After-снимок создаётся самим regression-тестом как `08-dnd-drop-target.png`; статический снимок не используется как единственное доказательство анимации — computed style проверен отдельно.

## CI merged product PR

Для product head `4b4087aaee09a518386d970eb97a7051ba0c37e4` уже успешны:

- [Scope](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51946732974)
- [Fast](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51946733054)
- [Production](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/51946732922)

Новые runs для этого evidence PR указываются в его описании. Локальный standalone-прогон и GitHub `visual-browser.yml` — разные проверки; один не подменяет другой.

## Открытые ограничения

- Не выполнены запуск и проход экранов на физическом Windows 10 + WebView2.
- Не выполнена финальная приёмка на физическом RX 7800 XT; демонстрационные значения в preview не являются телеметрией.
- Статические снимки не доказывают плавность анимации на целевом железе; для этого нужен ручной сценарий DND-04.
- Baseline отдельно не утверждался и не обновлялся ради зелёного теста.
