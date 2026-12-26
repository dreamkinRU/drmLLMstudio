# Stable v0.1.12 — матрица независимого обновления и нативной приёмки

Дата: 2026-12-22 (Europe/Moscow). Product First v3, [Issue #260](https://github.com/dreamkinRU/drmLLMstudio/issues/260), сессия `stable012-mxxtb9p3-p1piuaym` (слот B).
Область: только документация. Это материал на ревью, а не одобрение релиза или физическая приёмка.

**Итог: PARTIAL — целостность опубликованного релиза PASS, автоматический CI для точного SHA PASS, независимая физическая приёмка v0.1.12 NOT_RUN.** Новый продуктовый сбой независимо не воспроизведён. Сохранить опубликованный стабильный релиз; новая публикация, слияние и изменения main запрещены. Нативные контроли Qwen и оформления остаются открытыми.

## 1. Идентичность и очередь

- Закреплённый [main](https://github.com/dreamkinRU/drmLLMstudio/commit/6a915a75df8879a6cdbefca8bc7b184f952a146f): `6a915a75df8879a6cdbefca8bc7b184f952a146f` (слияние #252), дерево `85f0ddb8059330329382ca255aeb02f6c167a4e2`.
- Опубликованный [Stable v0.1.12](https://github.com/dreamkinRU/drmLLMstudio/releases/tag/v0.1.12): идентификатор релиза 491830540, опубликован 2026-12-21T20:41:59Z, не черновик и не предварительный релиз; [latest API](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/latest) подтверждает, что это последний релиз. Release target_commitish и [ссылка на облегчённый тег](https://api.github.com/repos/dreamkinRU/drmLLMstudio/git/ref/tags/v0.1.12) указывают на `ed677debd4eea27bd9a3d338096808be324b22d0` ([исходный коммит](https://github.com/dreamkinRU/drmLLMstudio/commit/ed677debd4eea27bd9a3d338096808be324b22d0)).
- [Точное сравнение](https://github.com/dreamkinRU/drmLLMstudio/compare/ed677debd4eea27bd9a3d338096808be324b22d0...6a915a75df8879a6cdbefca8bc7b184f952a146f): main опережает тег на 11 коммитов и не отстаёт. Изменения включают представление чата, план модели и покрытие контрактов/тестовых стендов (#254/#255/#252); файлы обновщика и workflow в список сравнения не вошли. Обе конфигурации — [тега](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/tauri.conf.json) и [main](https://github.com/dreamkinRU/drmLLMstudio/blob/6a915a75df8879a6cdbefca8bc7b184f952a146f/apps/desktop/src-tauri/tauri.conf.json) — объявляют версию 0.1.12. **Одинаковая строка версии не означает одинаковые бинарный файл или SHA исходного кода.**
- Рассмотрены [доска #223](https://github.com/dreamkinRU/drmLLMstudio/issues/223#issuecomment-7927774463), [передача работ #245 v5](https://github.com/dreamkinRU/drmLLMstudio/issues/245#issuecomment-7927061915), исторические [#224](https://github.com/dreamkinRU/drmLLMstudio/issues/224) и [PR #227](https://github.com/dreamkinRU/drmLLMstudio/pull/227). Готовая очередь включала #224/#225/#226/#250/#259/#260; устаревшие метки не дают права на новую работу. #226 имеет отдельный WORKING, #259 — независимый слот A. Пересечения с их областью работ нет; исторические статусы задач не изменены. #260 был OPEN без комментариев; [обратное чтение WORKING](https://github.com/dreamkinRU/drmLLMstudio/issues/260#issuecomment-7927861590) вернуло exactly this session. Утверждения в комментариях не являются атомарным доказательством.
- Исторический #227 обнаружил дефекты порядка и продвижения stable versus same-version Preview в кандидате v0.1.9; этот отчёт охватывает только изменения v0.1.12, а не второе ревью #220.

## 2. Инвентарь опубликованного релиза — независимо проверенные байты

Источник: [метаданные релиза](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/v0.1.12); ровно четыре загруженных ресурса, все с заявленным SHA-256. Для обычного обновления ZIP или установщик не требуется.

| Ресурс релиза | Asset ID | Байты | Заявленный SHA-256 (также вычислен локально) | Загрузка/хеш |
|---|---:|---:|---|---|
| [drmLLMstudio.exe](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/drmLLMstudio.exe) | 917792982 | 11893248 | `28d968b5487ab36209bf71c76c7e5d7e48c8524393d3f83c5b69c7e8536fea11` | PASS |
| [drm-stdio-local-worker.exe](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/drm-stdio-local-worker.exe) | 917792992 | 49883136 | `a4225b3793bf16864fdc453ecd093373f7f446e4a683bcec1aa5ee81e5ee3366` | PASS |
| [README.md](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/README.md) | 917792991 | 12770 | `709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f` | PASS |
| [SHA256SUMS.txt](https://github.com/dreamkinRU/drmLLMstudio/releases/download/v0.1.12/SHA256SUMS.txt) | 917792993 | 255 | `3f98948dec1b7072e59bba31b0985d86140e6906c5681170b559535f3300b55f` | PASS |

Новые независимые проверки в этой сессии:
1. Все четыре файла загружены напрямую с точных URL опубликованного тега через curl (каждый ответ HTTP 200); SHA-256 вычислен через sha256sum. Размеры и хеши совпадают с метаданными выше. Коннектор сначала вернул 404 для URL загрузки релиза, но прямой HTTPS-запрос успешен; это не было ошибкой релиза.
2. Фактически загруженный SHA256SUMS.txt размером 255 байтов содержит три дайджеста полезной нагрузки выше. Выполнен `sha256sum -c SHA256SUMS.txt`: оба EXE и README — OK. Манифест независимо хеширован и сверен с дайджестом release API.
3. Отдельно загружен Portable ZIP Production CI тега — [artifact 17478925473](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/artifacts/17478925473); локально вычисленный ZIP SHA-256 `1c6e169b99264f7faba4ee2fc6573111f4c3bdd45a4cdcf31eca6ac8956fcb00` равен метаданным Actions. Python zipfile/hashlib проверили размер и SHA-256 каждого элемента; все четыре фактических ресурса релиза сравнены **побайтово** с соответствующими элементами ZIP. Этот исполнитель не запускал исполняемые файлы.

## 3. Доказательства автоматического CI для точного исходного кода (новая проверка)

Запуски GitHub Actions получены по точному SHA head и событию push; все четыре завершились успешно с первой попытки. Ссылки ведут к исходным доказательствам CI, а не к повторно запущенным локально тестам.

| Источник | Fast | Production |
|---|---|---|
| ed677debd4eea27bd9a3d338096808be324b22d0 (опубликован) | [50893670194](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194) PASS | [50893670002](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002) PASS |
| 6a915a75df8879a6cdbefca8bc7b184f952a146f (текущий main) | [50901691466](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466) PASS | [50901691526](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526) PASS |

| Источник | Engineering | Browser | Core / Windows | Desktop Production | Публикация | Публикация Preview / сетевое обновление |
|---|---|---|---|---|---|---|
| Тег | [job 157096061187](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/job/157096061187) PASS | [job 157096061043](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/job/157096061043) PASS | [job 157096060575](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/job/157096060575) PASS | [job 157096059341](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157096059341) PASS | [job 157098592499](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157098592499) PASS | [job 157098595408](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157098595408) / [job 157098596338](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/job/157098596338) SKIPPED |
| Main | [job 157123533780](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/job/157123533780) PASS | [job 157123534313](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/job/157123534313) PASS | [job 157123534523](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/job/157123534523) PASS | [job 157123534191](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157123534191) PASS | [job 157125250352](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157125250352) PASS | [job 157125254515](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157125254515) / [job 157125254307](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/job/157125254307) SKIPPED |

Артефакты (метаданные API; на момент наблюдения флаг expiration равен false; независимо загружен только Portable ZIP тега):

| Запуск | Artifact ID | Имя | Байты архива | Заявленный дайджест архива | Истёк |
|---|---|---|---:|---|---|
| [50901691466](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466) | [17482091138](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691466/artifacts/17482091138) | desktop-browser-6a915a75df8879a6cdbefca8bc7b184f952a146f | 763441 | `sha256:f18491ef28671f3ba85920a5a54f57a4d8ca4515e987d856fa59dfa0d11239e8` | нет |
| [50901691526](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526) | [17481626174](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/artifacts/17481626174) | desktop-pe-observation | 917 | `sha256:2e7cbb7b683cc551f7ad8d938f221304c36a60b1fad7c743c1e18978221fa8fa` | нет |
| [50901691526](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526) | [17480767747](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50901691526/artifacts/17480767747) | drmLLMstudio-Portable | 20117623 | `sha256:5380431596ee0580efabf0079fa416464a603312dac7b1f6b193b1aa44ffb027` | нет |
| [50893670194](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194) | [17478161615](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670194/artifacts/17478161615) | desktop-browser-ed677debd4eea27bd9a3d338096808be324b22d0 | 763441 | `sha256:ecbd3cb45970a26237197a670162c60f71155bfd01e4dca3b86e211dc6269f94` | нет |
| [50893670002](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002) | [17479170538](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/artifacts/17479170538) | desktop-pe-observation | 920 | `sha256:a31b71b2df2d206b591dcdbf0355380bb9d22ea28c457cba9c52a28cfd58e1bf` | нет |
| [50893670002](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002) | [17478925473](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/50893670002/artifacts/17478925473) | drmLLMstudio-Portable | 20117354 | `sha256:1c6e169b99264f7faba4ee2fc6573111f4c3bdd45a4cdcf31eca6ac8956fcb00` | нет |

Проверены необработанные журналы обоих desktop-заданий. Используется Microsoft Windows Server 2025, образ исполнителя win25-vs2026 / 20261213.340.1, Rust 1.100.1, проверка Windows PowerShell 5.1. Оба журнала показывают:
- смешанный порядок stable/Preview, фильтрация черновиков, предпочтение stable, явный выбор Preview и продвижение той же версии — PASS;
- точный ручной выбор Preview, равенство хешей и защита от автоматического понижения версии — PASS;
- разностная подготовка файлов, отсутствие загрузки/замены worker и откат — PASS;
- проверка ZIP, откат при частичной замене, успешная замена и сохранение пользовательских данных — PASS;
- `PASS installed_cpu_gguf=1 streaming_fragments=1 stop_ack=1 sqlite_reopen=1 generations=2 warm_model_reuse=1`; закреплённый эталонный GGUF 1,185,376 байтов, SHA-256 `047bf46455a544931cff6fef14d7910154c56afbc23ab1c5e56a72e69912c04b`. Это приёмка на размещённом CPU, а не Windows 10/RX 7800 XT, Qwen3.8 или физический WebView2.
- Вывод хешей staging и встроенный тег сборки v0.1.12 — PASS. Шаг сборки нативного worker CPU/Vulkan успешен для тега и пропущен для main (восстановлен точный worker); доказательств выполнения на GPU нет.

**Main против опубликованного бинарного файла:** журнал desktop тега вывел `28d968b5487ab36209bf71c76c7e5d7e48c8524393d3f83c5b69c7e8536fea11`; журнал desktop main вывел `9c768f37fbaa4d6945ed97b47e23959a45b90f580d12fd6e448e38622eb2ada9`. Хеши worker и README в обоих журналах совпадают. Журнал публикации main в 21:22:55Z сообщает "Version already published; bump version for next update"; журнал публикации тега в 20:41:59Z выводит URL релиза. Успешное задание публикации main — намеренная холостая операция, а не новый бинарный файл Stable. Текущий релиз по-прежнему привязан к SHA тега.

## 4. Доказательства обновщика: изменения v0.1.12

Источник проверен на фактическом тегу:
- [portable_update.ps1, L85–195](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.ps1#L85-L195) проверяет точный URL ресурса, состояние и размер загрузки, SHA-256 каждого ресурса и строгую согласованность манифеста. Он сортирует допустимые опубликованные семантические версии, размещая stable перед Preview той же версии и учитывая числовые суффиксы, а также поддерживает точный ручной выбор тега. Более старая версия блокируется, включая автоматическое понижение до Preview той же версии. Предварительный релиз с более высокой версией может оказаться выше стабильного релиза с низкой версией, поэтому селектор нельзя называть работающим только со stable. В наблюдаемом [списке релизов](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases?per_page=100) v0.1.12 — самая высокая допустимая опубликованная версия и стабильный релиз; Preview с такой же или более высокой версией не наблюдался.
- [Windows test script, L20–74](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/scripts/test_portable_update.ps1#L20-L74) содержит тестовые сценарии смешанного порядка, защиты stable-to-Preview, ручного выбора той же версии и продвижения той же версии. Оба журнала заданий с точным SHA явно PASS. Таким образом, блокер порядка/продвижения #227 проверен как исправленный на уровне автоматического тестового стенда; это не новый реальный переход Preview-to-Stable.
- [portable_update.ps1, L99–116 and L157–195](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.ps1#L99-L195) хеширует существующие файлы, загружает только изменённые данные, проверяет загруженный манифест по дайджестам API и подготавливает полный проверенный инвентарь. При точном совпадении инвентаря возвращаются текущее состояние и нулевой объём загрузки.
- [portable_update.ps1, L198–274](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.ps1#L198-L274) заменяет только различающиеся фиксированные файлы пакета, откатывает резервные копии, ожидает исходный процесс, запускает самопроверку нового EXE и перезапускает приложение. [Rust adapter](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/src-tauri/src/portable_update.rs#L13-L20) встраивает тег сборки и передаёт помощнику установленные тег и текущую версию. [Windows fixture](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/scripts/test_portable_update.ps1#L82-L149) проверяет частичный откат и разностную подготовку с одним изменённым desktop и переиспользуемыми worker/README; фактический запуск и перезапуск установленной v0.1.11 -> v0.1.12 через UI независимо NOT_RUN.
- [UI presentation tests](https://github.com/dreamkinRU/drmLLMstudio/blob/ed677debd4eea27bd9a3d338096808be324b22d0/apps/desktop/tests/updates.test.mjs#L54-L64) проверяют локальные HH:MM, точный встроенный тег и метку неизвестной сборки. Исходные тесты и CI не измеряют физические подвал, обрезку и размеры. Нативная идентичность релиза независимо проверена только для байтов релиза, а не для установленной машины.

### Планируемая разница между v0.1.11 и проверенной опубликованной v0.1.12

Предыдущие значения SHA **заявлены** в [v0.1.11 release API](https://api.github.com/repos/dreamkinRU/drmLLMstudio/releases/tags/v0.1.11) и не являются хешами установки пользователя. Новые значения проверены в §2.

| Файл | Заявленный SHA-256 v0.1.11 | Проверенный SHA-256 v0.1.12 | Ожидаемое действие для чистой v0.1.11 |
|---|---|---|---|
| drmLLMstudio.exe | `d3a1a5b4792353496493c21f7c7e2c58c3aba4f322d575b8f99368d4fa101b81` | `28d968b5487ab36209bf71c76c7e5d7e48c8524393d3f83c5b69c7e8536fea11` | скачать |
| drm-stdio-local-worker.exe | `c8c286c7d5069f788219aa53461d83ea6b880b10f91a0e4696ba0a0f4262f2a8` | `a4225b3793bf16864fdc453ecd093373f7f446e4a683bcec1aa5ee81e5ee3366` | скачать |
| README.md | `709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f` | `709518832fd29c3d2f675d1eb698e923151524ebaca9b597ef1010e4ddf8737f` | переиспользовать |
| SHA256SUMS.txt | `c4f4e9200d8615f039f48d31a22f709f8adc1efa1ecd3bd96321571bbf289011` | `3f98948dec1b7072e59bba31b0985d86140e6906c5681170b559535f3300b55f` | скачать |

Ожидаемая полезная нагрузка: оба EXE и манифест = **61,776,639 байтов** (две загрузки полезной нагрузки, одна переиспользуемая полезная нагрузка и ещё 255 байтов манифеста), без накладных расходов HTTP. README переиспользуется. Worker между версиями меняется, поэтому нельзя утверждать, что при реальном переходе worker не загружается, только потому что разностный тестовый стенд прошёл. Расчёт основан на фактических метаданных публикации, **а не на измеренном трафике обновщика**; локальные хеши установленной копии могут отличаться. Точно такой же инвентарь v0.1.12 потребовал бы нулевой загрузки при условии совпадения фактических локальных файлов.

| Контроль | Статус доказательств | Оговорка |
|---|---|---|
| Выбор стабильной версии/релиза и регрессия legacy #227 | PASS (исходный код + CI fixture) | Инвентарь живого релиза прочитан; локальный вызов обновщика не выполнялся |
| Целостность опубликованных SHA-256/манифеста | PASS (независимые прямые загрузки + сравнение артефакта CI) | Все четыре файла, точный тег релиза |
| Отклонение хеша, разностная загрузка и откат | PASS (размещённый Windows fixture с точным SHA) | Синтетический инвентарь, а не реальный переход v0.1.11 -> v0.1.12 |
| Идемпотентность проверки обновления | PASS (тестовый стенд); реальная установленная v0.1.12 NOT_RUN | Необходимы точные локальные хеши |
| Автоматический перезапуск, фактическая установленная версия и SQLite после обновления на физическом ПК | NOT_RUN | Владелец сообщает, что кнопка работает; независимо это не наблюдалось |
| Сетевое задание обновления Preview для обоих точных SHA | NOT_RUN (SKIPPED) | Старые сетевые доказательства v0.1.9 не заменяют проверку |
| Горячее обновление до v0.1.12 с измеренными количеством файлов и байтами | NOT_RUN | Приведена только ожидаемая разница выше |

## 5. Матрица нативной и физической приёмки

Физическая основа для всех строк: **требуются Windows 10 + WebView2 + AMD RX 7800 XT; этот исполнитель не имел доступа к физическому компьютеру или среде выполнения.** Целевой опубликованный исходный код `ed677debd4eea27bd9a3d338096808be324b22d0`, отдельно текущий main `6a915a75df8879a6cdbefca8bc7b184f952a146f`. Точные хеши установленной копии до/после, сборка Windows, версия WebView2, среда драйвера/Vulkan, хеш модели GGUF и настройки для физической v0.1.12 недоступны; ни одна строка ниже не отмечена PASS или FAIL без фактического выполнения.

| Физический сценарий | Независимый статус v0.1.12 | Доказательства / отсутствующее измерение |
|---|---|---|
| Запуск Windows 10 WebView2; реальные загрузка GGUF, генерация, Stop, история и перезапуск | NOT_RUN | Размещённый CPU fixture PASS в §3; захватить нативные журналы, ОС/WebView2, хеш модели и идентичность SQLite до/после |
| Фактическая генерация GGUF на RX 7800 XT Vulkan | NOT_RUN | Размещённая сборка не является Vulkan inference; захватить backend/устройство/драйвер, хеш модели, число токенов запроса и генерации, VRAM и скорость декодирования |
| Финальный ответ Qwen3.8, бюджет рассуждений и декодирование | NOT_RUN | [#259](https://github.com/dreamkinRU/drmLLMstudio/issues/259) — отдельное расследование P0; в задаче описаны сообщённые симптомы, а не воспроизведённое доказательство; требуются одинаковые модель, настройки и оборудование |
| Skin Apply во время активности, восстановление, без перезагрузки сессии или перезапуска Core и потери состояния | NOT_RUN | Успех браузера не равен WebView2 под нагрузкой; область регрессии [#226](https://github.com/dreamkinRU/drmLLMstudio/issues/226) и продуктовая область [#250](https://github.com/dreamkinRU/drmLLMstudio/issues/250) остаются различными; записать тему до/после и непрерывность состояния/процесса |
| Физическое горячее обновление одной кнопкой v0.1.11 -> v0.1.12 | NOT_RUN | Владелец сообщает, что кнопка работает ([handoff v5](https://github.com/dreamkinRU/drmLLMstudio/issues/245#issuecomment-7927061915)); не предоставлены необработанный журнал сети/перезапуска, хеши установленного исполняемого файла до/после и точные оборудование/среда |
| Физические откат/перезапуск и неизменные пользовательские данные/SQLite | NOT_RUN | Размещённые тестовые стенды PASS; доказательства реального сбоя/восстановления и состояния БД до/после отсутствуют |

Унаследованный контекст (не новый PASS): [решение владельца #224](https://github.com/dreamkinRU/drmLLMstudio/issues/224#issuecomment-7910729356) сообщает об историческом физическом Win10/RX 7800 XT PASS для предыдущего релиза v0.1.9; точные SHA артефакта и необработанные журналы не предоставлены. [Владелец #245 о v0.1.11](https://github.com/dreamkinRU/drmLLMstudio/issues/245#issuecomment-7924803506) сообщает об одной генерации Vulkan0 на RX 7800 XT: qwen2 8.37 GiB, 27.62 t/s, 66/2048 токенов, VRAM 10.50/15.98 GiB, завершённый ответ. Предыдущий пустой/ошибочный ход не разрешён, повторная стабильность — NOT_RUN; ни это, ни отчёт владельца об обновлении одной кнопкой не доказывают v0.1.12 или Qwen3.8. Новая приёмка R1 protected release не утверждается; [журнал R1](https://github.com/dreamkinRU/drmLLMstudio/blob/6a915a75df8879a6cdbefca8bc7b184f952a146f/docs/engineering/R1_EVIDENCE_LEDGER.md) и [нативный план](https://github.com/dreamkinRU/drmLLMstudio/blob/6a915a75df8879a6cdbefca8bc7b184f952a146f/docs/engineering/R1_NATIVE_ACCEPTANCE_PLAN.md) сохраняют отдельные контроли.

## 6. Передача работ и ограничения

- На точной v0.1.12 независимо не воспроизведён дефект обновщика или продукта. Различие хеша desktop в неопубликованном main намеренно следует политике релизов и не является повреждением. В задаче этого отчёта не исправлять и не публиковать его повторно.
- MASTER/владелец должен сохранить отчёт как независимую проверку байтов релиза и автоматических доказательств, а не закрывать невыполненные физические контроли. Если позже появятся физические доказательства, приложить точные хеши установленной копии до/после, SHA исходного кода, ОС/WebView2/GPU/среду, модель/телеметрию, количество и байты обновщика, перезапуск и состояние SQLite/темы. Новый тяжёлый GUI-набор не запрашивается.
- Тесты не выдуманы и не запускались заново на Windows/Vulkan. Для области только документации приложение не пересобиралось. Существующий CI наблюдался, не повторялся. Локальный checkout недоступен: git ls-remote over HTTPS failed certificate validation; обход проверки TLS не использовался. Локальная проверка пробелов: отчёт отдельно помещён в staged в disposable Git snapshot и выполнен `git diff --cached --check` (PASS); это не тест полного checkout. PR comparison/readback — авторитетные удалённые проверки области.
- Отправить PR только с отчётом как Draft от закреплённого main и REVIEW с точным SHA head; без самостоятельной приёмки, DONE, изменений merge/release/tag, force=false.
