# Benchmark Lab baseline vX.Y.Z — template

**Physical baseline: NOT RUN. Template only; no measured values or raw logs are claimed.**

Issue: [#400](https://github.com/dreamkinRU/drmLLMstudio/issues/400). Procedure: [RUNBOOK_RX7800XT.md](../../tools/llama-native/bench/RUNBOOK_RX7800XT.md). Suite: [suite.v1.example.json](../../tools/llama-native/bench/suite.v1.example.json).

Для нового прогона скопируйте файл в `BENCHMARK_BASELINE_<version>.md`, замените `vX.Y.Z` на фактическую версию и заполняйте только из immutable owner evidence. Не редактируйте исторические baseline documents и не выдавайте synthetic/CI fixtures за физические замеры. Release publish запрещён этим template.

## 1. Run identity и budget

| Field | Owner value |
|---|---|
| Baseline version / issue / PR | NOT RUN |
| Source commit / clean checkout | NOT RUN |
| Worker SHA-256 / bytes / wire version | NOT RUN |
| PowerShell | Native Windows PowerShell 5.1 Desktop, exact version NOT RUN |
| Script encoding | UTF-8 BOM `EF BB BF` для `.ps1`/`.psm1`; проверено NOT RUN |
| Output directory / startedUtc / createdUtc (completion) | NOT RUN |
| Planned turns / output token budget | NOT RUN |

Budgeted example: 2 pinned GGUF, 6 fixed prompts, `repetitions=6`, `warmupRepetitions=1`, `outputTokens=128`, cold+warm — 28 planned turns и 3584 output tokens. Validator допускает 1–3 unique tiers и rejects suite выше 64 turns или 131072 output tokens. Для покрытия каждого fixed prompt выбирайте `repetitions >= prompts.Count`. CI не скачивает реальные GGUF.

## 2. Environment manifest

| Field | Required evidence | Status / link |
|---|---|---|
| OS | Windows 10 caption, version, `osBuild` | NOT RUN |
| WebView2 | Runtime `pv` для физического Inspector import | NOT RUN |
| CPU / RAM | Exact model, total/available RAM, background load | NOT RUN |
| GPU | RX 7800 XT, driver, native ready backend/device | NOT RUN |
| Conditions | Power plan, thermal, other GPU/inference tasks | NOT RUN |
| GGUF identity | Model/quant/revision/license/provenance, path, SHA-256, bytes | NOT RUN |
| Post-run identity | Worker и все GGUF revalidated; `identity_verification` raw record | NOT RUN |

`NOT_CAPTURED` и `NOT RUN` не заменяются нулями, estimates или выдуманными значениями.

## 3. Fixed workload и statistics

Зафиксируйте до запуска: prompts и их SHA-256/bytes, `seed=0`, samplers, response mode, context, output limit, threads, GPU layers, requested backend, repetitions, warmup и cache modes. Cross-tier сравнение требует identical settings, worker, hardware и conditions.

- **cold:** new worker process на measured repetition; warmup в отдельных процессах. Это не OS file-cache flush.
- **warm:** warmup и measured turns в одном resident process; process expected count = 1, turn expected count = repetitions.
- Все repetitions включены. Для TTFT, prefill/decode tokens/s, peak/steady worker RAM и device VRAM сохраняйте nearest-rank `median=p50`, `p95`, `min/max` и `sampleCount/expectedCount`; outliers не удаляются.
- TTFT — native `first_token_ms`, не end-to-end. Prefill tokens/s и device VRAM used — `derived`; decode tokens/s и native timings — `measured`. Worker RAM не подменяет system RAM; device VRAM не является process-attributed.

## 4. Calibration JSON contract

`benchmark-report.json` uses schema `drm.benchmark-lab.report.v1`. Один strict parser валидирует JSON перед тем, как он обновит BenchmarkLab и Resource Simulator; отдельный второй export format не требуется. Legacy v1 files остаются читаемыми, но отсутствующие metadata получают `NOT_CAPTURED`/`null`.

Для Benchmark calibration необходимы actual `placements` с backend/device и process coverage. Legacy/mixed/missing placement → `unknown`.

| Status | Meaning |
|---|---|
| `measured` | Fresh matching report: model SHA, context, GPU layers, threads/output/response, requested+actual backend/device и полное metric coverage. Used value — median; reason содержит p50/p95/n и measured/derived source. |
| `estimated` | Conservative `inferencePlan`; никогда не выдается за измерение и не заменяется derived benchmark value. |
| `unknown` | Missing metric/run/placement, incomplete coverage, identity mismatch, invalid/future timestamp. |
| `stale` | Matching report старше 10 минут; measured median может показываться только с явным stale warning. |

Cold/warm выбирается explicitly в Resource Simulator. Live PerformanceSnapshot и Benchmark measured sources не смешиваются. Профиль не применяется автоматически.

## 5. Raw-log manifest

Опубликуйте в одобренном владельцем evidence store direct links на `benchmark-report.json`, `suite.used.json`, `raw/raw.jsonl`, все `raw/*-ram.csv` и `stderr/*.log`, включая warmup processes. Локальный path не является evidence link.

| Tier | Cache | Report / suite | Raw JSONL | RAM CSV | Native stderr |
|---|---|---|---|---|---|
| small | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| small | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium (optional) | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium (optional) | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large (optional) | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large (optional) | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN |

Удалите строки unused tiers из versioned copy, не удаляйте raw records из evidence package. `raw.jsonl` должен содержать `config/load/turn/vram/process/identity_verification` records.

## 6. Results

Каждая ячейка заполняется как `median / p95; n=sample/expected` со ссылкой на raw evidence. Unused tiers удаляются; missing values остаются `NOT RUN`/`unknown`.

| Tier | Cache | TTFT ms | Prefill tok/s derived | Decode tok/s | Peak RAM | Steady RAM | Peak VRAM derived | Steady VRAM derived | Load/unload ms |
|---|---|---|---|---|---|---|---|---|---|
| small | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| small | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium (optional) | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium (optional) | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large (optional) | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large (optional) | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |

## 7. Owner acceptance checklist

- [ ] Native Win10 + RX 7800 XT run выполнен владельцем; нет WSL/Python/дополнительного runtime и нет CI model downloads.
- [ ] PowerShell 5.1 и UTF-8 BOM self-test PASS; exact command и environment записаны.
- [ ] Pinned identity до/после run совпала; budget и fixed workload не менялись после результатов.
- [ ] Direct raw-log links, repetitions, median/p50/p95, coverage, failures и outliers добавлены.
- [ ] Один и тот же validated report импортирован в BenchmarkLab и Resource Simulator на физическом WebView2; cold/warm и все four evidence states проверены.
- [ ] Independent review и явное owner acceptance получены. До этого baseline остаётся **NOT RUN**.
