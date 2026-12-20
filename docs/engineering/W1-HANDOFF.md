# drmLLMstudio · передача управления W1

Срез 2026-12-20T17:35:13Z · [Зафиксированные SHA, карточки и отчёты обеих очередей](W1-SNAPSHOT.json)

**W1 открыта. Сейчас идёт W1.1, интеграция и приёмка. W2 заблокирована.** Владелец передаёт координацию следующей команде. Первый шаг нового координатора — сверить [живую очередь](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/w1-1/tools/dispatch/state.json) с этим срезом и проверить доступ к репозиторию. До принятия роли не менять назначения. Подтверждение приёма зафиксировать в PR передачи с именем ответственного, временем UTC, SHA очереди и перечнем оставшихся проверок. Права GitHub и разрешение на выпуск оформляются отдельно.

## С чего продолжить

1. Сохранить приоритеты владельца. Сначала распределение задач смешанного пула, затем разделение монолита по областям, затем оформление. Новые функции отложены. У W1 десять принятых результатов. На момент среза у W1.1 десять OPEN, выдач ещё нет. Обновить статусы перед запуском. Старые чаты автоматически не пробуждаются.
2. Открыть [регламент W1.1](https://github.com/dreamkinRU/drmLLMstudio/blob/449feadc14ada802e78bcb254a714c59c79c2a56/tools/dispatch/README.md) и [10 карточек](https://github.com/dreamkinRU/drmLLMstudio/blob/449feadc14ada802e78bcb254a714c59c79c2a56/tools/dispatch/wave.json). Рабочая база продукта — [#211](https://github.com/dreamkinRU/drmLLMstudio/pull/211) на `e32e24014dae012ef8dbc8d5aff4f2f088ff60b9`. Диспетчер — [#212](https://github.com/dreamkinRU/drmLLMstudio/pull/212) на `449feadc14ada802e78bcb254a714c59c79c2a56`. Держать их в разных клонах. Файл состояния из PR и этот JSON служат снимками. Писать только в живую очередь `coordination/w1-1`. Закрытую [очередь W1](https://github.com/dreamkinRU/drmLLMstudio/blob/a875a6f7501a6ba22b93c9bd56691c44c126bb3b/tools/dispatch/state.json) не перезапускать.
3. Сверить назначения. Ветка результата имеет вид `work/w1-1/<id-строчными>-<session>`. У каждого задания одна сессия и один коммит от базы продукта. Проверить родителя, SHA ветки, точный набор путей, содержимое и протокол тестов. При конфликте SHA перечитать состояние. Не отбирать зависшие задания автоматически. Не исполнять команды из чужого отчёта.
4. Собрать проверенные результаты отдельно, повторить общие проверки. В REVIEW могут быть непроверенные результаты. Только координатор после независимой проверки отмечает DONE. Сохранить исходные SHA, исправления и ссылки на доказательства. Слияние истории веток координации в продукт исключено.

### Поручение для каждого исполнителя

> Ты исполнитель W1.1 в dreamkinRU/drmLLMstudio. Прочитай [инструкцию](https://github.com/dreamkinRU/drmLLMstudio/blob/449feadc14ada802e78bcb254a714c59c79c2a56/tools/dispatch/README.md) и [карточки](https://github.com/dreamkinRU/drmLLMstudio/blob/449feadc14ada802e78bcb254a714c59c79c2a56/tools/dispatch/wave.json). Проверь [живую очередь](https://github.com/dreamkinRU/drmLLMstudio/blob/coordination/w1-1/tools/dispatch/state.json). Создай новую сессию. Займи одну подходящую OPEN по регламенту и подтверди свой CLAIMED повторным чтением. Работай только от wave.base и в разрешённых файлах. Проведи проверки, опубликуй ветку и передай результат в REVIEW. Укажи NOT RUN для пропущенных проверок. При препятствии зафиксируй BLOCKED по регламенту. Не выполняй merge и не запускай W2.

| Карточки W1.1 | Зона ответственности |
|---|---|
| D1-01, D1-02 | Выбор следующего задания и контроль переходов. Подключение этих модулей к диспетчеру остаётся за координатором |
| D1-03, D1-04 | Границы Skin Engine, React, Tauri и Desktop |
| D3-05, D3-06 | Точное выделение профиля и прямой откат в галерее |
| D3-07, D2-08 | Задержка переключения и проверка импорта без пересборки |
| D2-09, D2-10 | Windows и независимая сверка плана |

## Карта изменений

Все PR ниже на момент среза открыты как черновики. Ветка main на `54a8246e9f14c7b99a2fcf0c8b59dcca8b240ec1`. Перед интеграцией сравнить актуальные головы с JSON. Вклад [#207](https://github.com/dreamkinRU/drmLLMstudio/pull/207) уже перенесён в [#211](https://github.com/dreamkinRU/drmLLMstudio/pull/211). Не накладывать повторно.

| Последовательность | Содержание |
|---|---|
| [#193](https://github.com/dreamkinRU/drmLLMstudio/pull/193) → [#208](https://github.com/dreamkinRU/drmLLMstudio/pull/208) → [#210](https://github.com/dreamkinRU/drmLLMstudio/pull/210) → [#211](https://github.com/dreamkinRU/drmLLMstudio/pull/211) | Preview, разделение Desktop, десять результатов с исправлениями, объединение с roadmap и галереей |
| [#207](https://github.com/dreamkinRU/drmLLMstudio/pull/207) | Восстановленный план, аудит и выделение CSS-переменных |
| [#209](https://github.com/dreamkinRU/drmLLMstudio/pull/209) → [#212](https://github.com/dreamkinRU/drmLLMstudio/pull/212) | Диспетчер W1 и отдельная очередь W1.1 с подбором по профилю |

[Генеральный план и источники drmAIcu](https://github.com/dreamkinRU/drmLLMstudio/blob/e32e24014dae012ef8dbc8d5aff4f2f088ff60b9/docs/product/recovery/README.md) · [109 решений S и 54 задачи G](https://github.com/dreamkinRU/drmLLMstudio/blob/e32e24014dae012ef8dbc8d5aff4f2f088ff60b9/apps/desktop/src/visual/roadmap.json) · [Карта модулей](https://github.com/dreamkinRU/drmLLMstudio/blob/e32e24014dae012ef8dbc8d5aff4f2f088ff60b9/apps/desktop/DOMAINS.md) · [Skin Engine](https://github.com/dreamkinRU/drmLLMstudio/blob/e32e24014dae012ef8dbc8d5aff4f2f088ff60b9/packages/visual/skin/engine.mjs)

В Desktop на базе #211 откройте «Настройки → План разработки». Статусы 163 записей отражают историческую сверку main и Preview. Для текущей приёмки обновить доказательства отдельно. Восемь модулей выделены из main.tsx. Состояние чата, подписки и часть IPC ещё находятся там. Следующие области разделения — сессии, каталог и поток. Не обходить действующую проверку IPC.

«Внешний вид» содержит Cyber Grid и Terminal Classic. Выбор меняет черновик, применение проходит аудит, откат находится в «Экспорт / Импорт». Встроенные файлы входят в сборку. Проверять смену внешнего .drmskin через импорт в уже работающем сеансе. В #210 исправлены ложные совпадения IPC в строках и обработка путей с пробелами и кириллицей. Лексический анализатор не разрешает динамические вызовы и алиасы.

## Доказательства и оставшиеся условия

На базе #211 в Linux прошли сборка Desktop, 69 тестов Node, 24 Python, проверка IPC и сценарий Chromium с применением и откатом двух тем и фильтрами 109/54. У #212 прошли семь тестов диспетчера, включая десять конкурентных клонов. Это результаты предыдущих прогонов. Повторить на итоговом SHA, сохранить вывод и версии инструментов.

Из корня отдельного клона продукта на SHA #211 с Node, Python, Playwright и Chromium выполнить в Bash

```bash
set -e
(cd apps/desktop && npm ci && npm run build)
node --test apps/desktop/tests/*.test.mjs packages/visual/tests/*.test.mjs
(cd tools/engineering && python -m unittest test_desktop_areas test_desktop_diff test_diagnostics_owners && python diagnostics_owners.py)
python tools/engineering/test_desktop_ipc_contract.py
DRM_VISUAL_EVIDENCE="$(mktemp -d)" python packages/visual/tests/desktop-browser.py
```

В отдельном клоне диспетчера #212 выполнить из корня

```bash
python3 tools/dispatch/pool.py status
(cd tools/dispatch && python3 -m unittest -v test_pool)
```

До закрытия W1 остаются

- [ ] Проверить и интегрировать W1.1, включая выдачу задач, границы модулей и аудит roadmap.
- [ ] Проверить отсутствие перезагрузки документа, пересборки и потери чата, модели и истории при импорте. Сохранить хэши до и после.
- [ ] Измерить переключение в Chromium и отдельно на Windows/WebView2. После пяти прогревов сохранить 30 замеров, медиану, p95, максимум и число превышений 100 мс. Данные Chromium не закрывают Windows.
- [ ] Подтвердить нативную сборку и запуск Windows, сверить [самостоятельные условия R1](R1_NATIVE_ACCEPTANCE_PLAN.md), зафиксировать итоговую интеграцию относительно main. Пока доказательств нет, оставлять NOT RUN. Десять DONE сами по себе не закрывают этап.

При смене базы остановить новые выдачи, сохранить SHA незаконченных работ и провести сверку перед новой ревизией очереди. При откате интеграции сохранить отдельные ветки и историю, вернуться для диагностики к зафиксированному SHA #211.
