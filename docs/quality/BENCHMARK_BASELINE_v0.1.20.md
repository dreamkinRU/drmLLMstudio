# Benchmark Lab baseline v0.1.20

**Physical RX 7800 XT baseline: NOT RUN.**

Документ фиксирует versioned workload, metric contract и форму будущего owner evidence. В репозитории пока нет физического run, поэтому числовых baseline values и ссылок на несуществующие raw logs здесь нет. Synthetic fixtures, Chromium screenshots и hosted CI не являются измерениями GPU.

Issue: [#374](https://github.com/dreamkinRU/drmLLMstudio/issues/374). Owner procedure: [RUNBOOK_RX7800XT.md](../../tools/llama-native/bench/RUNBOOK_RX7800XT.md). Template, не runnable baseline: [suite.v1.example.json](../../tools/llama-native/bench/suite.v1.example.json).

## 1. Versioned workload и comparability

Suite schema: `drm.benchmark-lab.suite.v1`; report schema: `drm.benchmark-lab.report.v1`; resident wire version: `2`.

До первого measured run владелец должен зафиксировать в `suite.used.json`:

- exact `sourceSha` чистого checkout и SHA-256 pinned worker;
- абсолютный path, SHA-256 и byte length каждого pinned GGUF; отдельно model name, quant, revision, license и provenance;
- три tiers exactly `small`, `medium`, `large`;
- fixed prompts, `seed=0`, samplers, `responseMode`, context, output limit, threads, GPU layers и backend;
- `repetitions=5`, `warmupRepetitions=1`, `cacheModes=["cold","warm"]` из template либо другое количество, зафиксированное **до** результатов;
- OS build, CPU/RAM, GPU/driver, power/thermal conditions и background load.

Example workload имеет `backend=vulkan`, `context=4096`, `outputTokens=256`, `threads=8`, `gpuLayers=1024`, `temperature=0.7`, `topK=0`, `topP=1.0`, `repeatPenalty=1.0`. Это настройки template, не утверждённый hardware passport и не measured result. Runner отклоняет placeholder identity при mismatch фактических worker/GGUF.

Fixed prompts template:

1. `Explain the difference between TTL and TTI in caching in three sentences.`
2. `Summarize a generic story about a lighthouse keeper in two sentences.`
3. `Explain insertion sort for an array of integers in four sentences.`

Cross-tier ranking разрешён только при identical model settings, workload, worker, hardware и environmental conditions. UI не строит automatic ranking. Сравнение разных quant, context, samplers или backend как одного controlled baseline запрещено.

### Cache и process boundaries

- **cold:** каждый measured repetition выполняется в новом worker process; warmup — в отдельных процессах. Это process-cold, не очистка OS file cache и не cold boot.
- **warm:** warmup turns и measured repetitions выполняются в одном resident process. Turn metrics имеют expected count `repetitions`; process metrics — expected count `1`.
- Последовательность prompts одинакова для tiers. Все repetitions включены; outliers не удаляются и описываются отдельно.

## 2. Metric contract

| Report field | Source | Definition |
|---|---|---|
| `ttftMs` | measured | Native worker `first_token_ms`; не end-to-end request/UI latency. |
| `prefillMs` | measured | Native final `prefill_ms`. |
| `decodeMs` | measured | Native final `decode_ms`. |
| `decodeTokensPerSecond` | measured | Native final `tokens_per_second` над decode interval. |
| `prefillTokensPerSecond` | derived | `prompt_tokens / (prefill_ms / 1000)`; не directly measured native rate. |
| `peakRamBytes` | measured | Maximum worker WorkingSet64/PeakWorkingSet64, sampler interval 100 ms; не system/private/commit RAM. |
| `steadyRamBytes` | measured | Nearest-rank median последних до 10 WorkingSet64 samples перед close stdin. |
| `deviceVramPeakUsedBytes` | derived | Maximum `gpu_total_bytes - gpu_free_bytes` по всем raw loading/ready/metrics samples; device-wide, не process-attributed. |
| `deviceVramSteadyUsedBytes` | derived | Nearest-rank median последних до 10 тех же device VRAM samples. |
| `modelLoadMs` | measured | Native ready report `model_load_ms`. |
| `loadWallMs` | measured | Wall clock от worker process start до ready event. |
| `unloadProcessMs` | measured | Wall clock от close worker stdin до process exit, включая process teardown. |

Каждый VRAM sample сохраняется в `raw/raw.jsonl` с native total/free и отдельным derived used. Missing metric остаётся `null` и отображается как «—»; zero не подставляется. `MEASURED_COMPLETE` требует полный фактический coverage всех 12 metrics во всех selected runs, иначе статус `MEASURED_PARTIAL`.

Statistics: nearest-rank, `median=p50`, `p95`, дополнительно `min/max` и `sampleCount/expectedCount` в JSON. В таблицах ниже каждая будущая ячейка должна иметь форму `median / p95; n=sample/expected`. p99 не утверждается при малом sample size.

## 3. Physical coverage — NOT RUN

| Tier | Cache | Status | Report | Raw log | Native stderr |
|---|---|---|---|---|---|
| small | cold | NOT RUN | — | — | — |
| small | warm | NOT RUN | — | — | — |
| medium | cold | NOT RUN | — | — | — |
| medium | warm | NOT RUN | — | — | — |
| large | cold | NOT RUN | — | — | — |
| large | warm | NOT RUN | — | — | — |

После owner run здесь нужны прямые ссылки на immutable `benchmark-report.json`, `suite.used.json`, `raw/raw.jsonl` и `stderr/*.log` для каждого run. Локальный путь `C:\...` сам по себе не является опубликованным evidence link.

## 4. Results — NOT RUN, без demo numbers

| Tier | Cache | TTFT ms | Prefill ms | Decode ms | Decode tok/s | Prefill tok/s derived | Peak RAM | Steady RAM | Peak VRAM derived | Steady VRAM derived | Model load ms | Load wall ms | Unload process ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| small | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| small | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |

Исторические значения из других documents не копируются в этот controlled baseline: у них может отличаться worker, model, workload, process boundary или hardware.

## 5. Performance Inspector integration

`BenchmarkLab` импортирует локальный measured JSON в Performance Inspector и показывает identity, environment, workload, три tiers, cold/warm coverage, median/p95, sample counts, measured/derived sources и unknown как «—». Parser fail-closed отклоняет estimated/malformed reports, duplicate tier/cache, inconsistent percentiles и forged complete status. Import не использует network и не запускает inference.

Synthetic parser/Playwright PASS доказывает только software import path. Физический import на Windows 10 + WebView2 остаётся **NOT RUN** до owner acceptance.

## 6. Required owner evidence и acceptance

Для перевода статуса из NOT RUN нужны все применимые элементы:

- [ ] exact Base/Head/source SHA, clean checkout и pinned worker SHA-256;
- [ ] `suite.used.json` с fixed prompts и тремя pinned GGUF identities/provenance;
- [ ] Windows 10 build, WebView2, CPU exact model, RAM, RX 7800 XT driver, power/thermal/background load;
- [ ] фактический PowerShell 5.1 command и complete/partial/failed status без перезаписи previous runs;
- [ ] direct links на report, raw JSONL и per-process stderr;
- [ ] repetitions, warmup, sample counts, median/p50/p95, min/max, failures и outliers;
- [ ] импорт именно этого measured report в Performance Inspector на целевом Windows/WebView2;
- [ ] независимое review и явное owner acceptance baseline.

Пока эти элементы отсутствуют, физический baseline остаётся **NOT RUN**, issue #374 не закрывается этим документом, и никакие synthetic values не становятся release thresholds.
