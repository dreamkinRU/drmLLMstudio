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