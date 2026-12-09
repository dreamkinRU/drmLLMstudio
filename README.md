# drmLLMstudio Web Lite
Мобильный кандидат по согласованному макету (Центр / Чат / Мониторинг / Настройки). Изолирован от desktop, Rust, IPC и CI.
## Запуск
Из корня репозитория: `python -m http.server 8000`, затем http://localhost:8000/apps/web-lite/ . На смартфоне нужен HTTPS-хост (например, GitHub Pages после отдельного решения владельца). file:// не поддерживается. Страница статическая, сборка не нужна; внешний runtime и модель загружаются только по кнопке. Не включать Pages или менять общую CI без согласования.
## Модель
SmolLM2-135M-Instruct, Apache-2.0, [репозиторий весов](https://huggingface.co/HuggingFaceTB/SmolLM2-135M-Instruct/tree/a91318be21aeaf0879874faa161dcb40c68847e9/onnx). Transformers.js 3.8.1 + ONNX Runtime. WASM q8 (~137 MB веса) по умолчанию, WebGPU q4f16 (~118 MB веса) по выбору; дополнительные файлы runtime/токенизатора. WebGPU требует shader-f16. Нет автоматического fallback с повторным скачиванием. Browser cache используется библиотекой, но может быть очищен системой; индикатор проверяет только записи конкретной ревизии в Cache API, не HTTP cache и не полную доступность. Веса не включены в git. Запросы обрабатываются worker локально, история в памяти вкладки, настройки localStorage. CDN и Hugging Face получают обычные сетевые запросы загрузки файлов; приложение не обещает полностью офлайн-режим. Стоп принудительно завершает worker и требует повторной инициализации из кэша. Ограниченная история: последние пять сообщений; качество русского языка не гарантируется.
## Проверка
- Открыть на Android Chrome по HTTPS; 320/390/430 px, все 4 вкладки, клавиатура и прокрутка, без горизонтального overflow.
- До загрузки сетевых запросов к модели/CDN быть не должно. Проверить WASM, загрузку, ошибку сети и повтор, тестовый prompt, собственный prompt, Stop/Unload, перезагрузку и кэш. WebGPU проверить отдельно на поддерживаемом устройстве.
- Проверить очистку только ключей конкретной ревизии модели (не других моделей/приложений). Проверить темы и увеличенный текст.
- Время до первого текстового фрагмента, полная длительность и символы/с — измеряемые значения. Не подменяют TTFT/токены/с. CPU/GPU/RAM и внутренние этапы неизвестны и не симулируются.
- Не реализованы: отдельный WebLLM backend, независимый raw ONNX диагностический движок, автоматическое сравнение нескольких runtime, полноценный Skin Studio/.drmskin, PWA/offline shell, APK, публикация Pages. Эти области требуют отдельной реализации/согласования.
- Статус: кандидат. Реальные тесты браузера/Android, загрузка весов и производительность не подтверждены.

## HTTPS preview
Отдельная ветка `pages/web-lite-preview` содержит только статические файлы сайта. В Settings → Pages выбрать Deploy from a branch, `pages/web-lite-preview`, `/(root)` и Save, если Pages не настроен для другой цели. Не переключать существующий сайт без проверки. Адрес после успешного deployment: https://dreamkinru.github.io/drmLLMstudio/ . Настройка Pages через текущий GitHub connector недоступна.

## Mobile Studio — расширение
Реализованы декларативная schema 1, .drmskin import/export, валидация цветов/контраста и границ, preview/apply/rollback, undo/redo черновика, до 20 именованных профилей, порядок/видимость/объединение блоков, глобальная плотность и индивидуальные переопределения, настройки контекста и sampling, фильтр журнала, менеджер одной модели, поиск команд, экспорт/копирование чата, повтор запроса, оценка контекста в символах. Studio загружается динамически. Встроенные инструменты хранения, геометрии и сравнения отключаемы; внешнего JS из конфигураций не исполняется. Сравнение — описательная статистика фактических ответов по профилям; не одинаковый workload. Диалог и замеры в памяти; конфигурация и профили localStorage. Экспорт может содержать личные данные, выполняется явно. Ограничения: нет DnD, внешнего SDK плагинов, raw ONNX/WebLLM, многомодельного каталога, Rule Editor/Validator, Watchdog, полного UI-auditor, токен/сек, PWA. Desktop .drmskin schema ещё не согласована; мобильная schema 1 не заявляет совместимости. Не выдавать эту стадию за завершённую мобильную студию.

## QA hardening
Акцентные цвета обязаны иметь контраст >= 3:1 на фоне и панели; текст >= 4.5:1. Удаление модельного кэша блокирует повторную загрузку до завершения, устаревшие проверки кэша игнорируются. Пустая генерация не входит в статистику. Если итоговый результат отсутствует, worker использует фактически переданные текстовые фрагменты. Это исправления логики, а не подтверждение UI-приёмки.

## Publication identity
Build studio-20261209-02 uses a visible build stamp and versioned URLs for all first-party CSS/JS/module/worker loads. Opening `?v=studio-20261209-02` also changes the document URL. This does not clear local model caches. Subsequent releases must bump the common asset version. The home screen has a direct Studio shortcut. GitHub Pages deployment success is not a browser-render verification.

## Cloud Chat — official provider APIs
Cloud Chat opens lazily from the main page and does not transmit local chat. OpenAI Responses, Anthropic Messages, Gemini streamGenerateContent via an optional owner-controlled gateway. See [gateway deployment](gateway/README.md). Static Pages does not deploy the gateway; catalog lists configured IDs. Provider keys are server-side secrets; no secrets are exported or stored persistently in browser. Real paid API requests require owner configuration. Build studio-20261209-03.
