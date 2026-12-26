# Benchmark Lab baseline v0.1.21

**Physical RX 7800 XT baseline: NOT RUN.**

**Harness / UI evidence: prepared for sprint 4; hosted CI status is recorded in the sprint PR, not here as a hardware result.**

Issue: [#392](https://github.com/dreamkinRU/drmLLMstudio/issues/392). Base: `b3f93833fc20e0206b96d582b7fa0df31626ec74`. Owner procedure: [RUNBOOK_RX7800XT.md](../../tools/llama-native/bench/RUNBOOK_RX7800XT.md). Suite template: [suite.v1.example.json](../../tools/llama-native/bench/suite.v1.example.json). Previous historical contract: [v0.1.20](BENCHMARK_BASELINE_v0.1.20.md); implemented in merged [#380](https://github.com/dreamkinRU/drmLLMstudio/pull/380).

Физические замеры выполняет только владелец вручную. В этом document нет demo numbers и выдуманных ссылок: пока нет owner run, raw logs и measured values остаются **NOT RUN**. Synthetic self-test, Chromium fixture и hosted Windows CI не являются RX 7800 XT measurements.

## 1. Sprint-4 harness additions

К versioned suite из #380 добавлены:

- environment metadata `osBuild`, `powerShell` и `webView2`; WebView2 version читается через штатный Windows Registry (`EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}`, value `pv`), без WSL/Python/дополнительного runtime;
- обязательный для физического runner native Windows PowerShell 5.1 Desktop check;
- per-process `raw/*-ram.csv` со всеми WorkingSet64/PeakWorkingSet64 samples, ограниченный 100000 samples буфер и fail-closed overflow;
- post-run SHA-256/byte-length revalidation pinned worker и всех GGUF; raw record `identity_verification` сохраняется перед report;
- Performance Inspector показывает OS build/PowerShell/WebView2. Legacy v1 reports без новых полей остаются валидными, но получают явный `NOT_CAPTURED`, не estimated values.

Suite schema остаётся `drm.benchmark-lab.suite.v1`, report schema — `drm.benchmark-lab.report.v1`, wire — `2`. Новые environment fields additive and optional для читателя старых отчётов; новый runner всегда записывает фактическое значение или `NOT_CAPTURED`.

## 2. Fixed workload и statistics

До measured run owner фиксирует `suite.used.json`: exact clean `sourceSha`, worker SHA-256, absolute path/SHA-256/bytes и provenance каждого GGUF, tiers exactly `small/medium/large`, fixed prompts, `seed=0`, samplers, response mode, context/output/threads/GPU layers/backend, repetitions, warmup и cache modes.

Template settings: `backend=vulkan`, `context=4096`, `outputTokens=256`, `threads=8`, `gpuLayers=1024`, `temperature=0.7`, `topK=0`, `topP=1.0`, `repeatPenalty=1.0`, `repetitions=5`, `warmupRepetitions=1`, `cacheModes=["cold","warm"]`. Это template, не measured hardware passport.

Fixed prompts:

1. `Explain the difference between TTL and TTI in caching in three sentences.`
2. `Summarize a generic story about a lighthouse keeper in two sentences.`
3. `Explain insertion sort for an array of integers in four sentences.`

- **cold:** new worker process для каждого measured repetition, warmup в отдельных процессах; это не OS file-cache flush и не cold boot.
- **warm:** warmup и measured turns в одном resident process; turn expected count = repetitions, process expected count = 1.
- Все repetitions включены. Nearest-rank `median=p50` и `p95`, дополнительно `min/max` и `sampleCount/expectedCount`; outliers не удаляются.
- Cross-tier ranking разрешён только при identical settings, workload, worker, hardware и environment. UI automatic ranking не строит.

## 3. Metric и raw-sample contract

| Metric | Source | Definition / raw evidence |
|---|---|---|
| TTFT `ttftMs` | measured | Native `first_token_ms`, не end-to-end/UI latency; raw turn record. |
| `prefillMs` / `decodeMs` | measured | Native final metrics; raw turn record. |
| `decodeTokensPerSecond` | measured | Native final `tokens_per_second` над decode interval. |
| `prefillTokensPerSecond` | derived | `prompt_tokens / (prefill_ms/1000)`; raw prompt tokens и ms сохранены отдельно. |
| `peakRamBytes` | measured | Maximum worker WorkingSet64/PeakWorkingSet64, 100 ms sampler; per-process RAM CSV. |
| `steadyRamBytes` | measured | Nearest-rank median последних до 10 WorkingSet64 samples перед close stdin; те же RAM CSV. |
| `deviceVramPeakUsedBytes` | derived | Maximum `gpu_total_bytes-gpu_free_bytes` по loading/ready/metrics samples; каждый sample в raw JSONL. |
| `deviceVramSteadyUsedBytes` | derived | Nearest-rank median последних до 10 device VRAM samples; device-wide, не process-attributed. |
| `modelLoadMs` | measured | Native ready `model_load_ms`; raw load record. |
| `loadWallMs` | measured | Process start → ready wall clock; raw load record. |
| `unloadProcessMs` | measured | Close worker stdin → process exit, включая teardown; raw process record. |

Missing values остаются `null` / «—», не нулями. `MEASURED_COMPLETE` требует полный coverage всех 12 metrics во всех declared tier/cache runs. Terminal error, nonzero exit, device mismatch, timeout или pinned-file mutation делают run failed/incomplete, не complete baseline.

## 4. Environment manifest — NOT RUN

| Field | Required owner evidence | Status |
|---|---|---|
| Source / worker | Clean commit SHA, worker SHA-256 и bytes, post-run identity record | NOT RUN |
| GGUF small/medium/large | Model/quant/revision/license/provenance, path, SHA-256, bytes | NOT RUN |
| OS | Windows 10 caption, version и отдельный `osBuild` | NOT RUN |
| Shell | Native Windows PowerShell 5.1 Desktop exact version | NOT RUN |
| WebView2 | Runtime `pv` version для физического Performance Inspector import | NOT RUN |
| CPU / RAM | Exact CPU model, total/available RAM и background load | NOT RUN |
| GPU | RX 7800 XT name, driver version, native ready `backend/device` | NOT RUN |
| Conditions | Power plan, thermal state, other GPU/inference processes | NOT RUN |

`NOT_CAPTURED` является honest unknown и не проходит environment acceptance. Владелец не должен устанавливать WSL, Python или другой runtime ради заполнения таблицы.

## 5. Raw-log manifest — NOT RUN

Каждый owner run получает новый immutable output directory. Перед acceptance нужно опубликовать direct links на все файлы, включая warmup processes:

| Tier | Cache | Report / suite | `raw/raw.jsonl` | RAM CSV | Native stderr |
|---|---|---|---|---|---|
| small | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| small | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN |

Expected package: `benchmark-report.json`, `suite.used.json`, `raw/raw.jsonl` (`config/load/turn/vram/process/identity_verification`), все `raw/*-ram.csv` и `stderr/*.log`. Локальный `C:\...` path не считается опубликованной evidence ссылкой. Исторические runs не перезаписываются.

## 6. Results — NOT RUN

| Tier | Cache | TTFT ms | Prefill ms | Decode ms | Decode tok/s | Prefill tok/s derived | Peak RAM | Steady RAM | Peak VRAM derived | Steady VRAM derived | Load ms | Load wall ms | Unload ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| small | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| small | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| medium | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large | cold | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |
| large | warm | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN | NOT RUN |

Будущая ячейка: `median / p95; n=sample/expected`. Значения из v0.1.20 или других documents не копируются без identical controlled conditions.

## 7. Performance Inspector и owner acceptance

Performance Inspector импортирует локальный `benchmark-report.json`, показывает identity/environment/workload, три tiers, cold/warm runs, median/p95, coverage, measured/derived sources и unknown. Import не использует network и не запускает inference. Synthetic browser PASS не заменяет физический Windows 10 + WebView2 import.

Для перевода baseline из NOT RUN требуется:

- [ ] exact source/worker/GGUF identity и post-run verification;
- [ ] заполненный environment manifest включая OS build, PowerShell 5.1, WebView2 и driver;
- [ ] direct links на complete raw-log manifest и фактический PowerShell command;
- [ ] repetitions/warmup/sample counts/median/p50/p95/min/max/failures/outliers;
- [ ] импорт именно этого report в Performance Inspector на целевом Windows/WebView2;
- [ ] independent review и явное owner acceptance.

До выполнения этих пунктов issue #392 остаётся открытым, физический baseline — **NOT RUN**, synthetic values не становятся release thresholds.
