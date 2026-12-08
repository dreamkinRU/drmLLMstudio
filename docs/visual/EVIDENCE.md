# Visual evidence and quality

Design Reference — цель; Verified Render — настоящий скриншот; Visual Baseline — отдельно принятый тестовый эталон. Не менять baseline ради зелёного теста. Фиксировать fixtures, viewport, DPI, шрифты, ОС/версию браузера; screenshot diff, interaction, DnD, resize, themes, клавиатура, настройки, импорт/экспорт, rollback, ошибки правил. Playwright не заменяет native Windows WebView2/Tauri и IPC/Rust тесты. Предлагаемые gates: typecheck/build, scope/dependency check, rule validation, regression, accessibility, performance, contract tests. Защита веток и независимость CI — владельцы репозитория/CI. Начальный PR не создаёт CI и не меняет настройки GitHub.

## Что известно из обсуждения

В разговоре создан браузерный proof of rendering React/TypeScript/CSS/SVG для Control Center и Settings и сравнительный HTML для оптимизаций. Ранее были также концепты, созданные генератором изображений; они не являются доказательством выполнения кода. Нативная сборка Rust/Tauri и фактические CPU/GPU/RAM не подтверждены. Не переносить демонстрационные цифры в критерии приёмки. Исходные экспериментальные файлы чата доступны отдельно от этой базы; публикация экспериментальных артефактов и выбор их места хранения — открытый вопрос. Production-код нового проекта не добавлен.

[Эталоны](references/README.md). При реализации сохранять реальные screenshot, версию/commit, сценарий, окружение, diff и фактический результат проверки. Baseline утверждается отдельно и не обновляется ради зелёного теста.
