# Native/Vulkan A/B — фактический реестр доказательств PR #157

Состояние реестра: **2026-12-11 UTC**. Источники: GitHub Actions run/job logs и артефакты, перечисленные ниже. Все результаты относятся к указанным SHA; они не являются измерениями последующего коммита с этим документом.

- Репозиторий: https://github.com/dreamkinRU/drmLLMstudio
- PR: https://github.com/dreamkinRU/drmLLMstudio/pull/157 (Draft; без слияния в `main` при записи реестра).
- Базовый HEAD: `9f31b7dfeb7f3226071e128a2d66d6c07613eaef`.
- Экспериментальный HEAD: `bad197199cac9d37910412e05e83092416ebce9d`.
- Base / `main` на момент записи: `4a66e87c38472de9a667c95db808829d8bda367f`.
- Workflow сравнивает свежий `CARGO_TARGET_DIR` и повторную команду с тем же каталогом на **одном Windows runner и одном checkout SHA**. Внешний межкоммитный compiled cache не использовался и не одобрен. CPU: `cargo +1.100.1 test --release --locked --offline --no-run`; Vulkan: `cargo +1.100.1 build --release --locked --offline --features vulkan --example vulkan_probe` через проверенный MSVC launcher.
- Важно: `cold` здесь означает *пустой target* при ранее скачанных зависимостях, а не полный сброс всех кэшей системы. `warm` — тот же target, идентичный вход, без изменения исходников. Это **не** проверка ускорения сборки следующего коммита.

## 1. Финальная приёмка и охват

| Метрика | Baseline | A/B-HEAD | Разница |
|---|---:|---:|---:|
| Workflow final acceptance | [48853756183](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48853756183) | [48865094354](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094354) | — |
| Время до проверенного результата (`cycle_metric.seconds`) | 642 с | 744 с | **+102 с (+15,9%)** |
| Обязательные gates | 9/9 PASS | 9/9 PASS | без снижения |
| Все завершившиеся workflow | 10/10 success | 11/11 success | дополнительный A/B workflow |
| Известные workflow-секунды | 2033 с (9/10) | 2641 с (10/11) | +608 с, **разный охват** |
| Известные job-секунды | 1550 с (11/12) | 2441 с (14/15) | +891 с, **разный охват** |
| Принятые повторные попытки / отмены, отражённые финальным отчётом | 0 / 0 | 0 / 0 | относится только к финальным циклам |

Показатели взяты из машинных `final-evidence.json` соответствующих запусков. ZIP-артефакты:

| SHA | Artifact ID | ZIP SHA-256 | Размер |
|---|---:|---|---:|
| `9f31b7d` | [16560875578](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48853756183/artifacts/16560875578) | `434d25a6f9778328c61c943c804c7786c475b67a3db9a79e731eb2e80dfdce2c` | 1172 bytes |
| `bad1971` | [16566295575](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094354/artifacts/16566295575) | `5dced8c4d534eef76a21319d278185ae35578962c4be291332f4f9b05e8592fa` | 1198 bytes |

Источники времени различаются: `cycle_metric` фиксирует время до последнего проверенного результата, `workflow_seconds` суммирует известные интервалы, `jobs_seconds` суммирует уникальные известные интервалы jobs. Интервалы перекрываются; суммы нельзя считать последовательным ожиданием. Неизвестные интервалы = **NOT MEASURED**, а не 0. На обоих HEAD покрытие времени неполное и разное. Удлинение на 102 с установлено **наблюдательно**; причинность исключительно A/B не доказана из-за очередей и параллельной нагрузки.

## 2. A/B артефакты: один успешный HEAD

[Run 48865094278](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094278), `bad197199cac9d37910412e05e83092416ebce9d`: 3/3 jobs success, CPU/Vulkan cold и warm возвращают exit=0.

| Режим | Cold seconds | Warm seconds | Cold / warm | Runner и проверка |
|---|---:|---:|---:|---|
| CPU | 351.2363195 | 0.1999841 | ~1756.3 | Windows `windows-2025-vs2026`, `cargo test --no-run` |
| Vulkan | 476.7959499 | 2.079717 | ~229.26 | Windows, реальная компоновка `vulkan_probe.exe`, **без запуска GPU** |

Машинные JSON-артефакты (один ZIP содержит ровно один режим):

| Режим | Artifact ID | ZIP SHA-256 | Размер |
|---|---:|---|---:|
| CPU | [16565456694](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094278/artifacts/16565456694) | `1573f8e169a7b5c1e91ff67cb6018377b74aebe5627f0fba47adf99080d0e4f5` | 997 bytes |
| Vulkan | [16564877991](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094278/artifacts/16564877991) | `a2f40970d3941509d90f3a17cbe5adacf938e2789c1ea8f3af743deff81c1040` | 1120 bytes |

В логах [CPU job 150266106419](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094278/job/150266106419) и [Vulkan job 150266106928](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094278/job/150266106928) значения подтверждены строками `observations`. Для Vulkan SHA-256 `vulkan_probe.exe` одинаковый в обеих фазах: `8b0f1be89b3f98bb8677cc04d7f0639e4361f07d2f36e185182a68507dac5b68`.

Контекст идентичности: Windows hosted image `20261207.335.1`, Rust `1.100.1`, CMake `4.5.0`, изолированный временный target, фиксированные SHA и source fingerprint. Скрипт проверяет отсутствие изменения source/environment/tools между фазами и возвращает FAIL при несоответствии. Наличие равных хешей на одном SHA не доказывает корректное межревизионное reuse. Реальный GPU, Vulkan inference и перенос compiled cache между запусками — **NOT RUN**.

## 3. Все шесть попыток A/B — провалы не скрыты

| № | Run / HEAD | Исход | Workflow с | Сумма jobs с | Первая подтверждённая причина |
|---:|---|---|---:|---:|---|
| 1 | [48859516345](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48859516345) / `ded27a4` | FAIL | 126 | 186 | CPU и Vulkan: preflight `checkout SHA mismatch`; сравнение merge SHA с checkout HEAD |
| 2 | [48863395849](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48863395849) / `1c6b1fa` | FAIL | 88 | 160 | Оба job: `checkout SHA mismatch` **после** попытки переопределить `GITHUB_SHA` |
| 3 | [48863984847](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48863984847) / `1bca9f3` | FAIL | 101 | 169 | В диагностике expected `8833a2a6f1f861bb02d045c66a7c7b97af24f23d` (merge), actual `1bca9f3...` (HEAD); нужен `--expected-sha` |
| 4 | [48864155870](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48864155870) / `749f841` | FAIL | 93 | 196 | CPU и Vulkan: `Missing environment identity: ImageOS, ImageVersion` из-за case-sensitive чтения Python `dict(os.environ)` |
| 5 | [48864566687](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48864566687) / `0a7b81f` | FAIL | 607 | 795 | CPU cold: `CMake Error: Could not create named generator` из-за пустого `CMAKE_GENERATOR`; Vulkan cold/warm **PASS**, отдельный artifact |
| 6 | [48865094278](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094278) / `bad1971` | PASS | 535 | 1006 | CPU и Vulkan обе фазы PASS |

Итого: 1/6 успешный workflow, 5/6 отказов, **1550 с** сумма интервалов workflow, **2512 с** сумма job-интервалов. Отдельная параллельная нагрузка; это **не** одно непрерывное 1550-секундное ожидание. Эти затраты разработки не включены в показатели *одного* финального цикла из раздела 1.

Отдельный artifact частично удачного Vulkan на `0a7b81f`: [16564273935](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48864566687/artifacts/16564273935), ZIP SHA-256 `d3c3d8316d55f4d69f6d3cc64dce1f33f2388045ed72c70cfbab6dfcd96cbfa0`. Его измерения **не объединять** с итоговой парой `bad1971`.

## 4. Обязательные проверки и границы

На `bad1971`: [Native run 48865094261](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094261) PASS: preflight, два реальных CPU-теста, сборка isolation host, реальный изолированный reference inference. [Vulkan run 48865094208](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094208) PASS: проверка SDK, preflight, link real probe, digest exe. [Engineering telemetry run 48865094228](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48865094228) PASS: 107 тестов на Windows и 107 на Ubuntu. Все 11 workflow на экспериментальном HEAD завершены success; финальный collector — success.

Изменения PR для A/B не затрагивали `crates/drm-platform/src/trust.rs`, production Native backend или политику межревизионного кэширования. Доказательства не разрешают ослаблять TRUST-01 / SEC-01 / CHAT-06, заменять real inference на probe или записывать test results в cache вместо повторного исполнения.

## 5. Статистическая и экономическая приёмка

**Достоверно:** повторная *идентичная* команда с уже собранным target занимает значительно меньше времени; собранный Vulkan exe имеет одинаковый хеш. **Не доказано:** ускорение полного CI или экономический выигрыш compiled cache на новой ревизии. Успешная выборка — ровно **n=1** пара на CPU и **n=1** пара на Vulkan (нет p50/p95/интервалов неопределённости). Характеристики очереди/ресурсов могут отличаться от базового цикла. Текущий общий цикл на 102 с длиннее, но это не причинная оценка A/B.

Для производственного решения потребуются авторизованный план репликаций, идентичные SHA/окружение/нагрузка/cache policy на сопоставляемых блоках, фактические queue/job timestamps, независимые обязательные gates и оценка эффектов на времени **до подтверждённого результата**. Для общего comparative benchmark регламент [comparative-benchmark-acceptance.md](comparative-benchmark-acceptance.md) отдельно требует по 20 независимых наблюдений в каждой ячейке матрицы OS/cache/scheduling; один CPU/Vulkan A/B не покрывает эту матрицу. Количественный порог ускорения не утверждён.

**Решение на `bad1971`:** A/B эксперимент воспроизводим как измеритель и все gates PASS; **production compiled cache не одобрен**. Этот документ — только запись ранее полученных фактов; его публикация порождает новый SHA и требует отдельно проверенного CI.
## 6. План повторяемости и условие допустимости кэша (проект, NOT RUN)

Статус этого раздела — **PROPOSED / NOT RUN**. Он не меняет исторические результаты разделов 1–5.

### Управление экспериментом и стоимость

`engineering-ab-cache.yml` переведён в режим **workflow_dispatch-only** с обязательным `candidate_sha` — ровно 40 строчных шестнадцатеричных символов. Перед каждым из двух независимых jobs сверяется результат `git rev-parse HEAD` с явно заданным commit SHA; перед запуском дорогостоящих команд остаются locked-preflight, контроль реального окружения и подтверждение источников. Права — только `contents: read`, `persist-credentials: false`; токен публикации, изменение default branch и запись compiled target в Actions cache **не добавлены**. Существующие обязательные Native/Vulkan/CI gates не отключаются и не считаются заменёнными A/B.

Механизм `workflow_dispatch` исполняет workflow из версии, которую GitHub разрешает диспетчеризировать (обычно default branch); возможность и источник запуска **не подтверждены** одним лишь коммитом в Draft PR. Не предполагать, что новый workflow можно запустить на PR ref до появления определения на default branch. Не менять `main` ради экспериментального запуска. Наблюдаемый эффект после публикации: новые PR commits **не должны** автоматически выделять три дорогостоящих A/B Windows jobs; отсутствие запущенных jobs само по себе не подтверждает корректность ручного dispatch. Основные gates продолжают работать независимо по своим `paths`.

### Воспроизводимая серия после разрешения запуска

1. **Предварительная регистрация:** конкретный immutable commit SHA; исходный Cargo.lock/feature matrix; CPU и Vulkan по отдельности; точная команда; входы и профили; целевая метрика `cycle_metric.seconds`; переменная `RUNNER_TEMP` и отдельный `CARGO_TARGET_DIR` для каждого наблюдения. Согласовать допустимый бюджет GitHub Actions, количество реплик и критерии приёмки **до** серии.
2. **Идентичность:** каждый независимый запуск сверяет `git rev-parse HEAD`, чистый tracked worktree, hash всех релевантных исходников/lockfiles/benchmarker и версию image, rustc/cargo, MSVC/SDK, CMake/Ninja, libclang, target triple, `GGML_NATIVE`, `GGML_CCACHE` и policy. Несоответствие — **INVALID**, не автоматически `0` секунд.
3. **Дизайн:** минимум **10 независимых сопоставимых полных циклов в каждой группе** для CI-regulation до/после; для общей [comparative-benchmark-acceptance.md](comparative-benchmark-acceptance.md) нужны **20 независимых наблюдений на каждую ячейку** её отдельной OS/cache/scheduling матрицы. Это разные протоколы. Между реальными GitHub jobs не объявлять отсутствующее равенство host/image/load; пары одного job показывать как paired cold/warm, а не как независимые полные CI.
4. **Контроль cold/warm:** cold — пустой и проверенный target, после уже разрешённого fetch locked dependencies. Warm — *тот же* target, тот же commit и эквивалентная команда. Для оценки альтернативы compiled cache нужен отдельный разрешённый сценарий с cache miss/hit, хешем архивов и размером, restore/save временем и независимым **исполнением тестов** в каждой фазе. Подмена `--no-run` реальным тестированием запрещена.
5. **Нагрузки и метрики:** фактические create/start/complete timestamps для workflow/job/step, queue seconds отдельно, observed wall time to verified result, sum known workflow/job durations, при наличии фактическая CPU/RAM/disk telemetry. Runner load и sampling interval явно; несуществующие инструменты — NOT MEASURED. Нельзя считать отличие Ubuntu/Windows, cold/warm или параллельной очереди изолированным эффектом кэша.
6. **Статистика:** n attempted/n valid/n failed/n cancelled; p50, nearest-rank p95, диапазон и предварительно определённая paired CI (например bootstrap 95% с seed и числом повторов) **только** при достаточной сопоставимой выборке. Не отбрасывать неудачные попытки и не усреднять несовместимые конфигурации.
7. **Решение:** обязательные gates на том же SHA и подтверждённая неизменность TRUST-01/SEC-01/CHAT-06; решение о production cache только после независимой приёмки владельца, проверенной целостности и доказанной экономии времени/стоимости. До тех пор статус **NOT APPROVED**.

### Анализ допустимости compiled cache, без активации

| Вариант | Происхождение и границы | Решение |
|---|---|---|
| Cargo registry index/archive + проверенные SDK/toolchain downloads | Существующая схема `drm-shared-v1`; lockfiles и проверка SDK/версий; не содержит compiled objects или test results. Уже применяется. | **Сохранить**, текущая политика. |
| Cargo target в том же job, том же SHA | Независимый временный target; идентичные источники, lockfile, toolchain, flags, host fingerprint; свежие тесты после build обязательны. | **Экспериментально PASS** для no-run/link. Не доказана выгода CI. |
| Compiled CPU target между run на том же commit/ref | Текущая Native workflow ограничивает ключ `ref + sha + image + Rust`, без `restore-keys`. Требуется дополнительно доказать fingerprint компилятора, CMake/MSVC/SDK, cargo features/flags, полный dependency graph, integrity/size/signature/provenance, проверку безопасного потребителя, неизменность полномочий и независимый тест. | **Условно допустимо для исследования**, не расширять до иных SHA/ref без одобрения. |
| Межкоммитный compiled cache (`restore-keys` fallback) | Непроверенные ABI/feature/config/dependency изменения, GitHub cache cross-ref/merge trust, возможность неполной/отравленной компиляции. | **BLOCKED / NOT APPROVED**. |
| Vulkan compiled objects / `GGML_CCACHE=ON` | В базовых workflow documented отсутствующие MSVC objects на линковке при ccache; отдельная независимая валидация link+GPU необходима. | **BLOCKED**; `GGML_CCACHE=OFF` не менять. |
| Кэширование PASS, бинарного trust verdict, model identity, inference или тестовых результатов | Не является повторной проверкой и не предоставляет launch permit; `trust.rs` проверяет bytes на существующем handle, а не полномочия исполнения. | **BLOCKED**. |

Модель угроз при решении о будущих кэшах: contents могут поступать из недоверенной PR среды; cache poisoning, cross-ref restore, нестабильные runner image tags, несовпадение toolchain/SDK/flags, подмена executable и TOCTOU. Порог безопасности — проверенное содержимое, доверенный источник expected digest, полномочия потребителя, контекст компиляции и неизменная обязательная проверка перед исполнением. Успешный `SHA256` один не даёт разрешения на launch. Не сохранять токены, пользовательские данные или пути с приватным содержимым. Новое кэширование **не реализовано** и не заявляется как оптимизация.

## 7. Независимая проверка протокола серии (2026-12-12 UTC, REVIEW ONLY)

**Проверенная ревизия:** `89f92d3f86c0d7d99a879e3d031f13d7fa5b719b`. Этот раздел — результат анализа исходников, **не** новые измерения. Экспериментальные запуски не инициировались; никакой cache restore policy не изменён.

| Инвариант / критерий | Наблюдение по исходникам | Решение |
|---|---|---|
| Фиксированный SHA | `cache_ab.py` сравнивает `git rev-parse HEAD` и expected SHA; `engineering-ab-cache.yml` содержит `candidate_sha` и две проверки checkout | **ПРОВЕРЕНО В КОДЕ**, ручной dispatch этой версии из Draft — NOT RUN |
| Воспроизводимые fingerprints cold/warm | `cache_ab.fingerprint` пересчитывает tracked исходники, инструменты и окружение до/после каждой фазы; источник и SHA проверяются | **ПРОВЕРЕНО В КОДЕ**, независимые CI runs не сопоставлены |
| Независимые наблюдения | Cold и warm выполняются последовательно на **одном runner и одном временном target**, поэтому это одна зависимая пара, а не две независимые реплики | **n=1** успешная пара CPU и **n=1** Vulkan; для статистической приёмки недостаточно |
| Сопоставление previous/candidate | `engineering-cache-observe.yml` запускает `revision=[previous,candidate]` в разных Windows jobs; идентичные runner, фоновая нагрузка, placement и очередь не гарантированы | **OBSERVATIONAL ONLY** |
| Равенство измеряемой работы previous/candidate | В `engineering-cache-observe.yml` флаг `--benchmark-sdk` применяется **только** к candidate, previous выполняет однократное `tree_hash` SDK | **НЕСОПОСТАВИМО ПО ВРЕМЕНИ**; сравнивать `collection_seconds` и `sdk_headers` между этими группами как ускорение нельзя |
| Контроль идентичности кэша | `cache_identity.py` требует точные fingerprints Rust/Cargo/MSVC/SDK/CMake/flags/lock/dependency/build inputs, выводит `cache_authorized: false`; `collect_cache_identity.py` пишет `OBSERVED_NOT_APPROVED` | Результат ограничен проверкой идентичности, **не** разрешает cache reuse |
| Учёт очереди | GitHub run/job timestamps доступны отдельно; `cache_ab.py` в JSON содержит длительность команд через `perf_counter_ns`, но не queue wait и не полный CI | Queue и wall-to-verified-result **НЕ ИЗМЕРЕНЫ** в самом A/B JSON; требуют отдельного коллектора |
| Выборка/статистика | План раздела 6 предполагает минимум 10 независимых полных циклов в каждой CI-группе; общая матрица OS/cache/scheduling — минимум 20 независимых наблюдений на ячейку | **NOT RUN**; p50/p95/95% paired CI для эффекта ускорения **НЕ ОЦЕНЕНЫ** |
| Контроль исходов | Все шесть исходных A/B попыток (5 FAIL, 1 PASS) сохранены в разделе 3 | Нельзя исключать неудачи из оценки стоимости; отдельные jobs и workflow могут перекрываться |

**Дополнительная граница интерпретации:** ранние A/B измерения `cargo test --no-run` CPU и `vulkan_probe` linkage не равны выполнению всех CI тестов. Отдельная серия для оценки выигрыша production compiled cache должна заново выполнять все применимые обязательные gates, независимо от наличия cached target. Предложенная методика `10 + 10` независимых полных циклов — план для регуляции CI, **не факт проведённого эксперимента** и не разрешённый бюджет. Правило 20 наблюдений в каждой ячейке относится к другой, полной OS/cache/scheduling матрице.

**Проверка до интерпретации будущих артефактов:** каждый сравниваемый job должен иметь run ID, attempt, checkout SHA, команду, версию collector, полный fingerprint, статус, интервалы queue/start/complete и доказательство холодного reset или warm prime. При расхождении источника, нагрузки или cache policy — помечать пару **NOT COMPARABLE**, не объединять выборки и не вычислять «экономию». Если target missing/measurement failed — **FAIL**, если нет телеметрии — **NOT MEASURED**, а не 0. Ни один интервал не экстраполировать на полное CI без фактического финального collector.

**Вывод:** протокол достаточен как **проект правил фиксации**, но ещё **не прошёл статистическую приёмку**. Исследование `cache-observe` способно собрать identity, однако пока не доказывает ускорение due to несбалансированной работы и независимых runner. Production compiled cache **NOT APPROVED**. Дорогие повторные серии не запускались. Исправление исследовательского workflow для строго равной работы является отдельным будущим действием и в данном этапе не выполняется.

## 8. Stage 2 Native Cache: изолированный транспорт подтверждён (run 48899857420)

**Решение: ACCEPTED — только передача карантинного compiled artifact, не compiled-cache reuse.** Проверен HEAD `8b3ed2b800a6082808d93d269a66bdede270ae36`, изолированный исходный SHA `e0d148e26cb444a3e1ff91983ea51551cfcb9297`, base/main `4a66e87c38472de9a667c95db808829d8bda367f`. Источник: [workflow run 48899857420](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899857420), реальные jobs/logs и артефакты.

| Independent job | GitHub job ID | Фактический результат |
|---|---:|---|
| `source` — baseline preflight, `cargo test --release --locked --offline --no-run`, архивирование | [150387795798](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899857420/job/150387795798) | **SUCCESS**; 8/8 transport regressions PASS; baseline release compile `3m 05s` (Cargo) |
| `candidate-tests` — candidate preflight, fresh target, реальные CPU-тесты | [150387795276](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899857420/job/150387795276) | **SUCCESS**; 2 passed/0 failed; release compile `5m 25s` (Cargo) |
| `inspect-transfer` — download из этого run, SHA256, происхождение, ZIP inventory, без extract/execute | [150390595848](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899857420/job/150390595848) | **SUCCESS**, `INTEGRITY_ONLY_NO_RESTORE` |

Фактические артефакты:
- [quarantined-native-cpu-target, ID 16584120195](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899857420/artifacts/16584120195): transport ZIP 126827742 bytes; GitHub upload/download outer SHA256 `8bc8daa0c3a1d778c8342585fa460df461f7358c3048dc5e12d8238483f1ef78`. Записанный в baseline manifest SHA256 *внутреннего* ZIP `eee29dc5fa0347ed09ac15dac54cdd82fd271006f1f0fa66c3640fe35dd17bfa`. Важно не смешивать эти два разных ZIP.
- [native-transport-integrity-only, ID 16584470638](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899857420/artifacts/16584470638): 418 bytes, SHA256 `1291f15a472bd64bf78177e971178419fdd50cd83e1fbc8a4792276ea067ae61`; **независимо скачан, локально проверен SHA256 и прочитан JSON**, `archive.files=1002`, `archive.uncompressed_bytes=716870671`, `integrity_checked=true`, `same_run_provenance_checked=true`, `tests_must_run=true`, `restore_authorized=false`, `execution_authorized=false`, `provenance_trusted=false`.

Предыдущая попытка [48899050720](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48899050720) завершилась двумя FAIL из-за отсутствовавшего `cargo-fmt.exe` в минимальной установке Rust 1.100.1, а `inspect-transfer` был SKIPPED. Коммит `8b3ed2b` добавил `--component rustfmt` **в обоих Windows jobs**, не отключая preflight, и последующий запуск прошёл 3/3.

**Граница приёмки:** получены доказательства карантинной передачи, *не* безопасного межревизионного restore/execute, не trusted provenance/attestation, не экономии полного CI. Разные jobs работали на независимых runners; времена `3m05s` и `5m25s` не являются сопоставимой cache-on/off парой. `GGML_CCACHE=OFF`; production compiled cache **NOT APPROVED**; обязательные TRUST-01/SEC-01/CHAT-06 не обходились. При записи этого раздела отдельные full CI Native, Vulkan и final acceptance ещё не были приняты как полный набор. Отчёт о полном цикле 1–2 остаётся **OPEN**, хотя узкая приёмка транспорта Stage 2 — **ACCEPTED**.

## 9. Завершение Stage 2 CI на документационном HEAD 6746c66 (фактическая приёмка)

**Подтверждённое состояние**: PR #157 остаётся Draft, open, unmerged; head `6746c66a024c4d7d64c58a6d4faaee75b2983b9e`, tree `a07fd74372bb8179b4997bcce4de47fb486bbe9e`, main/base `4a66e87c38472de9a667c95db808829d8bda367f`. GitHub Actions API подтвердил **14/14 workflow success** для этого HEAD (pull_request, attempt 1); ошибок/отмен в наборе нет. Протокол транспорта Stage 2 и обязательные gates сохранены.

**Независимые обязательные проверки:** [Native 48900862012](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48900862012), job [150391958212](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48900862012/job/150391958212) — **SUCCESS**, native preflight, compile/test executable, fixed reference worker, 2/2 CPU tests, сборка isolation host, реальный изолированный reference inference: `fixture.result=pass`, `reference.result=pass`, проверка отсутствия host-only canary и cleanup PASS. [Vulkan 48900861922](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48900861922) — SUCCESS. [Final acceptance 48900861889](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48900861889), job [150391231855](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48900861889/job/150391231855) — **SUCCESS**; upload final evidence SUCCESS.

**Независимо скачан и прочитан** final artifact [16583902916](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48900861889/artifacts/16583902916): `final-ci-evidence.zip` SHA256 `e62e81fa8c428247e6f194fc394cb706fb24222a64030f27168c97e11d550d06`, ZIP содержит `final-evidence.json` (schema 2), `gates.status=PASS`, `verified=9`, `required=9`, `cycle.status=PASS`, `cycle.seconds=465.0`. Его девять обязательных workflow/runs: desktop 48900862072, telemetry 48900861936, ci-evidence 48900861835, sandbox-compat 48900861862, main-smoke 48900861833, shared-environment 48900861800, core 48900861841, native 48900862012, vulkan 48900861922 — каждый PASS.

**Особенность конечного evidence:** собственный final run 48900861889 в `final-evidence.json` ещё записан как `conclusion=null`, потому что collector снимал состояние во время собственного исполнения. Последующее независимое получение `fetch_workflow_run_jobs` и `fetch_commit_workflow_runs` подтвердило окончательный `success`; не подменять снимок новой вымышленной записью. В evidence `workflow_time.known_seconds=2271` (13/14 известных на момент среза), `job_time.known_seconds=2810` (20/21), `retries=0`, `cancelled=0`, без времени собственного незавершённого final job. Это суммы длительностей перекрывающихся jobs/workflows, **не** wall-clock ожидание.

**Сопоставление:** текущая зафиксированная метрика времени до обязательного проверенного результата — **465 с**. Исторический A/B baseline в разделе 1 — 642 с (арифметически -177 с, -27,6%), предыдущий эксперимент — 744 с (-279 с, -37,5%). Эти SHA/наборы дополнительных workflow/время нагрузки и policy **не составляют рандомизированную или сопоставимую выборку**; разницу нельзя приписывать Native Cache, переносам или изменениям scheduler. Для CI-regulation требуются 10 независимых сопоставимых полных циклов в каждой группе; для отдельной сравнительной OS/cache/scheduling матрицы — 20 на ячейку. Причинное ускорение и экономический выигрыш: **NOT PROVEN**.

**Решение:** завершающая проверка Stage 2 на HEAD `6746c66` — **PASS / ACCEPTED**, все девять обязательных gates сохранены и все 14 workflows закончились success. **Отчёт 1–2 о фактической приёмке CI закрыт только для данного HEAD**; статистическая/production оптимизационная приёмка остаётся **OPEN / NOT APPROVED**. Карантинный перенос артефакта продолжает иметь `restore_authorized=false`, `execution_authorized=false`, `provenance_trusted=false`; `GGML_CCACHE=OFF`, production compiled cache **NOT APPROVED**. Документирование этих фактов создаёт следующий SHA; его собственные CI проверки должны быть приняты отдельно и не объявляются PASS заранее.

## 10. Этапы 3–4 — Build once / Scheduler: наблюдаемая стоимость и ограничение экспериментальных запусков

**Проверено GitHub на HEAD `cfbc54876b7aca59b3bf6a5642905cb5fd45bc83`**: 14/14 workflows SUCCESS, 9/9 required gates PASS, `cycle.seconds=525.0` в final evidence. Фактические интервалы (GitHub REST runs/jobs/steps; UTC):

| Windows job | Run/job | Job duration | Подтверждённый compile/link |
|---|---|---:|---|
| Native CPU, reference + isolation | [48902025416](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025416) / 150395222768 | 306 с | CPU compile step 227 с, `2/2` tests, `reference.result=pass`, `fixture.result=pass` |
| Vulkan real probe link | [48902025327](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025327) / 150395222382 | 522 с | Link step 471 с; `GGML_CCACHE=OFF` |
| Quarantined previous CPU build | [48902025292](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025292) / 150395222139 | 310 с | baseline compile step 254 с |
| Quarantined candidate CPU with independent tests | 48902025292 / 150395222470 | 343 с | fresh CPU compile and tests (Cargo `5m 03s`, `2/2` PASS) |
| Transport inspect | 48902025292 / 150397806461 | 16 с | Independent SHA256/provenance PASS; archive restore/execute prohibited |
| Desktop | [48902025286](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025286) / 150395222165 | 382 с | desktop native tests 224 с; separate desktop toolchain target |

**Scheduler:** все перечисленные Windows jobs созданы 2026-12-11 23:57:13 UTC и начали исполняться 23:57:15 UTC (2 с от job creation); на этом запуске GitHub queue не объясняет 525-секундный verified critical path. Vulkan завершился 00:05:57 UTC, final collector — 00:06:41 UTC. Конкурентность экспериментальных CPU source/candidate и native — фактический overlap, но **не** доказательство замедления Vulkan из-за конкуренции; jobs размещаются на независимых hosted runners, фоновая нагрузка неизвестна.

**Build-once граница:** существующий `llama-native.yml` выполняет обязательный fresh/revision-specific CPU build, tests и реальный isolated reference; `vulkan-candidate.yml` проверяет другой backend/toolchain/SDK/flags. Без проверенной compatibility/provenance повторное использование их binaries/target запрещено. Экспериментальный transport уже принят как quarantined integrity-only, однако на каждом PR-коммите выполнял две дополнительные CPU-сборки и отправлял ~126,8 MB artifact, не ускоряя ни один обязательный gate. Cache observation добавлял ещё 4 Windows jobs (ABBA/BAAB) для identity-only, без production cache. Это подтверждённое **дублирование затрат на эксперимент**, не кандидат на runtime compiled-target reuse.

**Выбранное изменение scheduler/cost:** только два дорогостоящих исследовательских workflow `engineering-compiled-cache-transport.yml` (3 jobs) и `engineering-cache-observe.yml` (4 jobs) переведены в **`workflow_dispatch`-only**. Это устраняет их автозапуск на каждом следующем PR commit; тесты `test_compiled_cache_transport.py` (8), `test_collect_cache_identity.py` (7), `test_compiled_cache_experiment.py` (7) остаются под обязательным `engineering-main-smoke.yml` и `engineering-telemetry.yml`, оба выполняют unittest discovery по `test_*.py`. `llama-native.yml`, `vulkan-candidate.yml`, `desktop-candidate.yml`, `engineering-ci-final.yml` и профиль 9 gates **не менялись**. Никакого отключения TRUST-01/SEC-01/CHAT-06, compiled restore, model bypass или weakening preflight.

**Предел доказательства:** dispatch нового определения в Draft PR может быть недоступен до наличия workflow в default branch; это ранее зафиксировано в разделе 6. Ни ручной запуск, ни выигрыш полной end-to-end длительности **ещё не проверены**. Целевая экономия без повторного запуска — 6 экспериментальных Windows jobs на PR SHA (2 transport CPU + 4 cache observation), плюс зависимый Ubuntu inspect; это **сокращение запланированных работ, не наблюдённое ускорение 525-секундного цикла**. Тестовые gates обязаны проходить на новом коммите. Статистика 10+10 полных CI и 20/cell матрицы отсутствует. Production cache **NOT APPROVED**, `GGML_CCACHE=OFF`.

## 11. Этапы 3–4: полная CI-приёмка и наблюдаемая стоимость на HEAD 5f8f1b42

**Итог фактических GitHub API и downloaded artifact:** для `5f8f1b42c73beda86c40c071c73f79fdc8263e8a` все **12/12** PR workflow завершились `success`; `Engineering CI final acceptance` [48906256601](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48906256601), job `150409822971`, **SUCCESS**, `Vulkan` [48906256662](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48906256662), job `150409823936`, **SUCCESS**. `Native` [48906256626](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48906256626), job `150409823995`, **SUCCESS**: preflight PASS, 2/2 CPU tests, `reference.result=pass`, `fixture.result=pass`. `Desktop` [48906256639](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48906256639) SUCCESS. Все 9 обязательных gates сохранены.

**Независимо скачан и прочитан** final GitHub artifact [16585319429](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48906256601/artifacts/16585319429), ZIP SHA256 `09a9c78604e2abb277cce121aa2a91258539efc45f48ef6368d0051c40a5d1ed` соответствует метаданным и upload log; `final-evidence.json` schema 2 содержит `cycle.status=PASS`, `cycle.seconds=496.0`, `gates.status=PASS`, `verified=9`, `required=9`, `retries=0`, `cancelled=0`. Собственный Final run `48906256601` в JSON ещё имеет `conclusion=null`, потому что collector фиксирует snapshot до окончания собственного job; последующий GitHub API подтвердил `success`.

**Фактические, полностью завершённые job timestamps из GitHub REST (created/started/completed; UTC)** дают следующую арифметику. В отличие от final artifact (`job_time.known_seconds=1668`, 13/14, не включающий собственный незавершённый Final job), здесь учтён **и его окончательный интервал 539 с**. Job duration — `completed_at - started_at`, queue — `started_at - created_at`; отдельные overlapping jobs суммируются.

| Метрика | До: HEAD `cfbc5487` | После: HEAD `5f8f1b42` | Наблюдаемое изменение |
|---|---:|---:|---:|
| GitHub PR workflows, все завершены SUCCESS | 14 | 12 | −2 |
| GitHub jobs, полная выборка | 21 | 14 | −7 |
| Job-seconds, включая Final | 3353 | 2207 | **−1146 с (−34,2%)** |
| Сумма job queue-seconds | 49 | 26 | −23 с (не end-to-end экономия) |
| Verified required-gates wall-clock `cycle.seconds` | 525 | 496 | **−29 с (−5,52%)** |
| Native CPU job | 306 | 388 | +82 с |
| Desktop job | 382 | 305 | −77 с |
| Vulkan link job | 522 | 494 | −28 с |
| Final acceptance job | 566 | 539 | −27 с |

Сведения о предыдущем HEAD: [Native 48902025416](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025416), [Vulkan 48902025327](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025327), [Final 48902025337](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025337), [transport 48902025292](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025292), [cache observation 48902025373](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48902025373). Две последние исследовательские группы занимали **669 + 509 = 1178 job-seconds**, из них 1162 Windows и 16 Ubuntu. Другие обязательные jobs изменили свои времена; поэтому суммарная наблюдаемая разница равна **1146**, а не 1178. Нельзя считать 1178 доказанным снижением совокупного runner time.

**Критический путь** `5f8f1b42`: начало обязательных workflow 2026-12-12 00:30:31/32 UTC, последний обязательный gate Vulkan закончил job в **00:38:47 UTC**; финальный collector job закончился **00:39:32 UTC** (не включён в определение 496-секундного required-gates cycle). Native job: 00:30:33–00:37:01 (388 с), CPU compile 308 с. Vulkan job: 00:30:33–00:38:47 (494 с), внутри Vulkan build шаг 7m09s, real link digest `EEB162F307E310C28F670AB72CADA9718FA1B5DCC68EEF0C5024C8C8101417E3`; GPU execution **NOT RUN**. Между созданием и стартом основных Windows jobs — 1–2 с. Истинная очередь GitHub на данном запуске не bottleneck; основной critical path — Vulkan linking.

**Решение:** Stage 3 `Build once` и Stage 4 `Scheduler` — **ACCEPTED по фактической приёмке CI и снижению наблюдаемой суммарной занятости runners**. Причинное ускорение wall-clock на 29 с **NOT PROVEN** (разные SHA и нагрузка Windows-hosted runners, нет сбалансированной выборки); статистические требования 10 полных сопоставимых циклов на группу и 20 на ячейку другой матрицы — **OPEN**. Production compiled-cache restore/execute **NOT APPROVED**; `GGML_CCACHE=OFF`, TRUST-01/SEC-01/CHAT-06 не обходились. Публикация этого документального раздела создаёт новый HEAD, его собственные CI должны быть проверены отдельно.

## 12. Этап 5 — изолированный Native Dependency Cache (CPU/Vulkan), фактическая приёмка same-SHA

**Контекст:** PR #157, code HEAD `6c8abaaa4ada32ee8867f0518a1ad75cef08aa08`, tree `e9431ed480ea8aceefe9ae2b1dd9951ad3ec26e1`. Эксперимент [run 48909959535](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48909959535) завершился **success (2/2 jobs)**; `cpu` job `150422487093`, `vulkan` job `150422486673`, оба `success`. До запуска новой экспериментальной матрицы оба Windows jobs выполняли pinned Rust 1.100.1, `CI-PREFLIGHT PASS`, exact candidate SHA checkout, offline Cargo; по 7 независимых Python unit tests прошли (проверки целостности, quarantine copy, provenance replay, backend mismatch, ABI-fingerprint inputs, CPU test counts, Vulkan binary digest). `GGML_CCACHE=OFF`.

**Фактический upstream:** `llama-cpp-sys-2=0.1.161` и `llama-cpp-2=0.1.161` закреплены `tools/llama-native/Cargo.toml` и `Cargo.lock`, с `default-features=false`. В точном upstream [utilityai/llama-cpp-rs tag 0.1.161, llama-cpp-sys-2/build.rs](https://github.com/utilityai/llama-cpp-rs/blob/0.1.161/llama-cpp-sys-2/build.rs) проверены: включение `GGML_VULKAN=ON` при feature `vulkan`, `cmake::Config`, передача `CMAKE_*`/`GGML_*`, `LLAMA_BUILD_SHARED_LIBS`, `LLAMA_LIB_PROFILE`, `LLAMA_STATIC_CRT`, `cargo:rerun-if-changed` для `build.rs` и исходников llama.cpp. Собственного `build.rs` внутри `tools/llama-native` нет: он поставляется registry-crate. Ключ совместимости экспериментального кэша не включает сам Git SHA, но учитывает backend, версии Rust/Cargo, MSVC cl/link binary hashes, Windows SDK header/library digest, Vulkan SDK header hash, libclang DLL, CMake version/generator, runner image/OS, flags, locked dependencies, upstream crate source tree и build.rs. Отсутствие GitHub image label помечается `UNVERIFIED-IMAGE`; такого fingerprint **недостаточно для доверенного cross-revision restore**.

| Реальный эксперимент | Cold (сек) | Warm (сек) | Cold/Warm | Артефакт и независимая проверка |
|---|---:|---:|---:|---|
| CPU `cargo +1.100.1 test --release --locked --offline -- --test-threads=1` | **220.4832523** | **0.5411759** | **407.42×** | [CPU artifact 16588638389](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48909959535/artifacts/16588638389), ZIP SHA256 `83e3f6b220af16745ecd5941877328ae43dd96cb9bee49b71f9a18e4eeba140e` |
| Vulkan `cargo +1.100.1 build --release --locked --offline --features vulkan --example vulkan_probe` | **438.5743122** | **0.1718935** | **2551.43×** | [Vulkan artifact 16588916110](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48909959535/artifacts/16588916110), ZIP SHA256 `a417ddcc549834a61c5b6f7745419386cf5753b4ac755416aa98b99617233241` |

**Независимая проверка:** оба ZIP скачаны и их полные SHA256 сравнили с метаданными GitHub. JSON `schema=1`, `source_sha=6c8abaaa...`, `run_id=48909959535`, `run_attempt=1`, `status=SAME_SHA_QUARANTINE_ONLY`. CPU: `test_counts=[2,0]` на cold и warm, `SAME_SHA_DIFFERENTIAL_PASS`, `verified_files=16`, `archive.uncompressed_bytes=401824022`, fingerprint `474e2e479abb9a1c6cf4a797bf086a08285590828474fdf7f07d62bba5c22d9f`. Vulkan: binary SHA256 cold/warm `18416c8eaec9cac6152ec89fe1e9ad1e9994b7fabde52c2e0995488f9aebab22`, GPU execution `false`; `verified_files=18`, `archive.uncompressed_bytes=563508380`, fingerprint `d123af2c5d2d9052c9cfa4f9f19ebd65b0fe93b5b0e0ed7d609e5550e3425932`. В обоих: `integrity_checked=true`, `same_run_provenance_checked=true`, `restore_authorized=false`, `execution_authorized=false`, `provenance_trusted=false`, `production_restore_authorized=false`, `cross_revision_reuse_proven=false`. Проверенное копирование ZIP происходит **только в карантин**, без внедрения в `CARGO_TARGET_DIR` и без запуска его файлов.

**Диагностика экспериментальных падений и исправления:** [48908632263](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48908632263): ошибочное предположение о `ImageVersion/RUNNER_ARCH`; исправлено в `d447cfb`. [48908843898](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48908843898): отсутствовал `WindowsSdkDir` и fallback Windows Kits; исправлено в `e56b9fe`. [48909077722](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48909077722): `dict(os.environ)` потерял Windows case-insensitive lookup для `ProgramFiles(x86)`; исправлено в `b8e262b`. [48909252240](https://github.com/dreamkinRU/drmLLMstudio/actions/runs/48909252240): ошибочный шаблон `build/llama-cpp-sys-2-*/out`; независимым скачиванием старого quarantine artifact `16584764424` подтверждён реальный шаблон `release/build/llama-cpp-sys-2/<hash>/out`, 16 native файлов (401840226 байт), исправлено в `6c8abaaa`. Все ошибки предшествовали достоверному cold/warm evidence, не должны учитываться как успешные замеры.

**Интерпретация и решение:** Stage 5 принят **только как эксперимент идентичности, same-run quarantine integrity и same-SHA cold/warm differential**. `407×` и `2551×` получены при повторной сборке с тем же `CARGO_TARGET_DIR`, runner, SHA, параметрами, а не с восстановлением compiled library в новом PR revision; их **нельзя** называть ускорением полного CI или экономией cross-revision кэша. Эксперимент не доказывает полноценный ABI-safe linker reuse, signed provenance/attestation, независимый source commit compare, cross-run trust, физический Vulkan GPU inference. Production compiled cache **NOT APPROVED**. `GGML_CCACHE=OFF`; TRUST-01/SEC-01/CHAT-06 не обходились. На момент составления раздела обязательные Vulkan run `48909959434` и Final acceptance `48909959441` на исходном code HEAD ещё `in_progress`, поэтому полный релизный CI-цикл этого HEAD **не принят**. Документационный коммит порождает новый SHA и требует отдельной приёмки.
