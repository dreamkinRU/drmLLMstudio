# Local benchmark harnesses

## Benchmark Lab v1 — budgeted 1–3 tier suite and calibration export

Для #400 используйте native PowerShell 5.1 harness: [owner runbook Windows 10 + RX 7800 XT](RUNBOOK_RX7800XT.md), [budgeted suite template](suite.v1.example.json), [runner](Invoke-BenchmarkLab.ps1) и [synthetic self-test](Test-BenchmarkLab.ps1). Example содержит 2 pinned GGUF, 6 fixed prompts, 6 repetitions и 28 turns/3584 output tokens; validator допускает 1–3 tiers и rejects budget выше 64 turns/131072 tokens. Schema v1 JSON валидируется одним strict parser и обновляет BenchmarkLab + Resource Simulator с actual placements, cold/warm выбором и `measured/estimated/unknown/stale`; Derived values остаются derived. [Baseline template](../../../docs/quality/BENCHMARK_BASELINE_vX.Y.Z.md) остаётся **NOT RUN** до owner measurements. PowerShell files имеют UTF-8 BOM; старые reports без новых metadata/placements импортируются, но не калибруют unknown fields.

```powershell
& './tools/llama-native/bench/Test-BenchmarkLab.ps1'
```

Этот self-test не запускает inference и не измеряет GPU. Не используйте `-ExecutionPolicy Bypass`; execution policy изменять не требуется в уже одобренном acceptance host.

## Legacy Qwen3.6 vs Qwen3.8 comparison (AGENT-01 / A04 / #259)

Ниже сохранён исторический Python harness для paired comparison. Он требует Python и **не является** owner runbook для целевого Windows 10; новые budgeted measured reports создавайте через Benchmark Lab v1.

Scenario for Issue #259 acceptance step 3: identical model/settings/hardware,
separate prefill / decode / RAM / VRAM / token counts, measured values only.

## What is measured (never derived)

| Field | Source |
|---|---|
| `prompt_tokens`, `generated_tokens`, `finish_reason`, `output_token_limit` | native `Metrics` events (final report) |
| `prefill_ms`, `decode_ms`, `first_token_ms`, `elapsed_ms` | native `Metrics` events |
| `worker_tokens_per_second` | native final report (over the decode interval) |
| `backend`, `device`, `gpu_total_bytes`, `gpu_free_bytes`, `gpu_layers_requested` | native placement metrics |
| `gpu_layers_reported`, `gpu_model_buffer_mib`, `host_model_buffer_mib` | worker stderr `placement.log` (llama.cpp loader summary) |
| `worker_peak_ram` peak working set | OS sampler (Windows `Get-Process` WorkingSet64; Linux `VmHWM`) |

Derived ratios (decode/prefill tokens/s from raw ms and token counts) are
written in a separate `derived` block and must be labeled derived in any report.
Prompts are recorded as `sha256` + byte length only.

## Physical acceptance (Windows 10, RX 7800 XT) — NOT_RUN in CI sandboxes

1. Build the worker on the pinned commit:
   `cargo build --release --locked --features local-worker,vulkan --bin drm-stdio-local-worker`
   (in `tools/llama-native/`).
2. Place both GGUF files (Qwen3.6, Qwen3.8, identical quant) in one directory.
   Verify they differ only in model version: record file sha256 and size.
3. Fixed workload `prompts.json` (3–5 prompts, same for both models).
4. Run, per model, cold and warm, with identical settings:

   ```
   python tools/llama-native/bench/run_qwen_comparison.py \
     --worker <path>/drm-stdio-local-worker.exe \
     --model qwen3.6.gguf --model qwen3.8.gguf \
     --prompts prompts.json --runs 5 \
     --backend auto --context 4096 --output-tokens 512 --threads 8 --gpu-layers 1024 \
     --out results.jsonl
   python tools/llama-native/bench/run_qwen_comparison.py ... --warm --out results-warm.jsonl
   ```

5. Environment fingerprint to record: OS build, GPU driver, CPU, RAM,
   commit SHA, worker binary sha256, background load. Compare within the same
   machine only.
6. Fill the acceptance table from `results*.jsonl`: per model — prompt tokens,
   generated tokens, prefill ms, decode ms, decode tokens/s (native),
   finish_reason distribution, worker peak RAM, VRAM (device free after load,
   reported offloaded layers, model buffer MiB). Mark anything not captured as
   NOT_RUN; never present a calculated value as measured.

## Sandbox check (no worker, no model)

```
python tools/llama-native/bench/run_qwen_comparison.py --self-test
```

Self-test covers the wire frame codec, metrics parser and placement-log parser
only. It performs no inference and claims no performance result.
