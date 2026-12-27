# Benchmark Lab baseline v0.1.23

**Physical RX 7800 XT baseline: MEASURED_COMPLETE — owner run 2026-12-27.**

Report: `drm.benchmark-lab.report.v1`, status `MEASURED_COMPLETE`, run `20261227T142712Z-4c97d0c4a7c6407ebd35359f856d8d60` (`C:\drm-benchmark\runs\...\benchmark-report.json`, raw `raw/raw.jsonl`). Schema validated with the repo parser (`parseBenchmarkReport`, apps/desktop). Procedure: [RUNBOOK_RX7800XT.md](../../tools/llama-native/bench/RUNBOOK_RX7800XT.md).

## Environment (as recorded in report)

- OS: Windows 10 Pro 10.0.19045; Windows PowerShell 5.1.19041.2673; WebView2 159.0.4402.78
- CPU: Intel Xeon E5-2678 v3 @ 2.50GHz; RAM 64 GiB (68593377280 B); background processes 221, CPU load 6%
- GPU: AMD Radeon RX 7800 XT, driver 32.0.32029.2010 (placements: `backend=vulkan`, device `Vulkan0`)
- Worker: `drm-stdio-local-worker.exe` SHA-256 `c03370d1babee18bb665ca2d440fcfafd0480192c8bc040836f1689a4fcc2055` (release v0.1.23 asset), wire 2
- Suite source SHA: `bc2e0f8a95756c5fef7b9640b90d7ff666127d42` (suite prepared at v0.1.22 checkout; worker binary is v0.1.23 — noted honestly)
- Workload: 6 fixed prompts, seed 0, temp 0.7, topK 0, topP 1.0, repeatPenalty 1.0, responseMode model_default, repetitions 6, warmup 1, cacheModes cold+warm, 28 planned turns / 3584 output tokens, context 4096, outputTokens 128, threads 8

## Tiers

| Tier | Model | SHA-256 | Bytes | Settings |
|---|---|---|---|---|
| small | Qwen3.6-35B-A3B-UD-IQ2_M.gguf | 2be7ef1e…403d43 | 11522702304 | vulkan, ctx 4096, gpuLayers 1024 (full offload, 41/41 layers) |
| medium | Qwen3.8-27B-Q4_K_M.gguf | e00082f7…3e520 | 16810714336 | vulkan, ctx 4096, gpuLayers 40 (partial offload) |

## Measured results (median=p50, nearest-rank; p95; n=6 turns)

### small — Qwen3.6-35B IQ2_M, full GPU

| Metric | cold | warm |
|---|---|---|
| TTFT ms (measured) | 594 (p95 795) | 307 (p95 326) |
| prefill ms | 445 (p95 635) | 150 (p95 165) |
| decode ms / 128 tok | 4037 (p95 5965) | 3984 (p95 5959) |
| decode tok/s (measured) | 20.56 | 20.83 |
| prefill tok/s (derived) | 44.78 | 139.39 |
| device VRAM peak used (derived) | 13.51 GiB | 13.54 GiB |
| worker peak RAM | 1.52 GiB | 1.52 GiB |
| model load ms | 7062 | 7106 |
| unload ms | 349 | 361 |

### medium — Qwen3.8-27B Q4_K_M, 40 GPU layers

| Metric | cold | warm |
|---|---|---|
| TTFT ms (measured) | 2844 (p95 3236) | 2955 (p95 2997) |
| prefill ms | 2609 (p95 3001) | 2733 (p95 2754) |
| decode ms / 128 tok | 44302 (p95 47355) | 45037 (p95 45086) |
| decode tok/s (measured) | 2.79 | 2.84 |
| prefill tok/s (derived) | 7.94 | 8.01 |
| device VRAM used (derived) | ~11.05 GiB | ~11.05 GiB |
| worker peak RAM | 7.37 GiB | 7.37 GiB |
| model load ms | 9183 | 8823 |
| unload ms | 1104 | 1260 |

## Notes

- All placements `vulkan / Vulkan0` with full sample coverage (cold: 6 processes, warm: 1 process, 6 turns each); identity re-verified after run.
- warm vs cold: TTFT improves ~2x on small tier (594→307 ms), decode rate unchanged (~20.6 tok/s); medium tier shows no warm gain at this size (host-RAM bound with 40/… layers on GPU).
- Worker exit code 0 on clean shutdown after v0.1.23 fix #413 (BrokenPipe = EOF).
- thermal: NOT_CAPTURED. VRAM figures are device-wide, not process-attributed.
