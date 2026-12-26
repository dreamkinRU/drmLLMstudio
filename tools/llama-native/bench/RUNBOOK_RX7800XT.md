# Benchmark Lab — ручной прогон на Windows 10 + RX 7800 XT

Этот runbook предназначен для владельца и физического железа. CI и synthetic self-test не выполняют inference и не создают performance baseline. Текущий физический статус: **NOT RUN**.

Связанные материалы: [versioned suite](suite.v1.example.json) · [runner](Invoke-BenchmarkLab.ps1) · [self-test](Test-BenchmarkLab.ps1) · [baseline v0.1.21](../../../docs/quality/BENCHMARK_BASELINE_v0.1.21.md).

## 1. Границы и необходимое окружение

- Windows 10 x64, штатные Windows PowerShell 5.1 и .NET Framework; существующий pinned `drm-stdio-local-worker.exe`.
- Три владельцем выбранных GGUF для tiers `small`, `medium`, `large`, исходный checkout точного commit и RX 7800 XT.
- Python, WSL, Cygwin, MSYS и установка дополнительных runtime **не требуются и не должны предлагаться**.
- Запуск выполняется из корня source checkout в уже одобренном владельцем PowerShell 5.1 host, где разрешён запуск локальных acceptance-скриптов. Не используйте `-ExecutionPolicy Bypass` и не ослабляйте execution policy. Если хост блокирует скрипт, остановитесь: владельцу нужно штатно разрешить или подписать конкретный скрипт.
- Перед замерами закройте другие inference/GPU-задачи, игры и тяжёлые фоновые процессы. Зафиксируйте power/thermal conditions и оставшуюся фоновую нагрузку. Не запускайте параллельно другие benchmarks.

Проверка версии:

```powershell
$PSVersionTable.PSVersion
```

Ожидается `Major=5`, `Minor=1`, `PSEdition=Desktop`. Runner повторно проверяет это и останавливается при несоответствии; это не причина устанавливать другой runtime. В report также сохраняются OS build, PowerShell version, GPU driver и WebView2 `pv` из штатного Windows Registry. `NOT_CAPTURED` для WebView2 не закрывает environment acceptance для v0.1.21.

## 2. Synthetic self-test без GPU и GGUF

Из корня checkout:

```powershell
& './tools/llama-native/bench/Test-BenchmarkLab.ps1'
```

Единственное допустимое сообщение:

```text
BENCHMARK_LAB_SELF_TEST_PASS synthetic only; no inference, GGUF model or GPU benchmark executed
```

Self-test проверяет parse, suite validation, file identity tamper rejection, wire roundtrip/truncation, VRAM bounds, cold/warm/partial aggregation, WebView2 registry query и sampler текущего процесса включая RAM CSV. Он **не** проверяет физический worker, модель, Vulkan или RX 7800 XT.

## 3. Зафиксировать source, worker и модели до замеров

Выполните из корня чистого source checkout. Команды заполняют копию example suite через штатные `git`, `Get-FileHash` и `Get-Item`; example hashes являются placeholders, не baseline identity.

```powershell
$repo = (Get-Location).Path
$sourceSha = (git -C $repo rev-parse HEAD).Trim()
if ($sourceSha -cnotmatch '^[0-9a-f]{40}$') { throw 'Invalid source SHA' }
$dirty = @(git -C $repo status --porcelain)
if ($dirty.Count -gt 0) { throw 'Source checkout is dirty; use a clean pinned checkout' }

$workerPath = 'C:\tools\drm-stdio-local-worker.exe'
$models = @{
  small  = 'C:\models\small.gguf'
  medium = 'C:\models\medium.gguf'
  large  = 'C:\models\large.gguf'
}
$evidenceRoot = 'C:\drm-benchmark'
$null = New-Item -ItemType Directory -Force -Path $evidenceRoot
$suitePath = Join-Path $evidenceRoot 'suite.v1.rx7800xt.json'
$suite = Get-Content -LiteralPath './tools/llama-native/bench/suite.v1.example.json' -Raw | ConvertFrom-Json
$suite.sourceSha = $sourceSha
$suite.workerSha256 = (Get-FileHash -LiteralPath $workerPath -Algorithm SHA256).Hash.ToLowerInvariant()
foreach ($tier in $suite.tiers) {
  $modelPath = $models[[string]$tier.tier]
  $item = Get-Item -LiteralPath $modelPath -Force
  $tier.model.path = $item.FullName
  $tier.model.sha256 = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
  $tier.model.bytes = [long]$item.Length
}
$suite | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath $suitePath -Encoding UTF8
Get-Content -LiteralPath $suitePath -Raw
```

Пути выше — примеры; замените их на фактические локальные пути. Проверьте выведенный suite до inference:

- `sourceSha` совпадает с проверяемым commit, worker собран именно из него;
- у всех tiers одинаковые `backend`, `context`, `outputTokens`, `threads`, `gpuLayers`, если результаты будут сравниваться между tiers;
- fixed prompts, `seed=0`, sampling, `repetitions`, `warmupRepetitions` и `cacheModes` не менялись после начала серии;
- model hash и byte length соответствуют именно выбранным GGUF. Runner проверяет worker/model identity до запуска и повторно после всех repetitions; mismatch или замена файла во время run останавливает report.

Сохраните отдельно модель, quant, revision, license и источник каждого GGUF: локальный path и hash не заменяют model card/provenance.

## 4. Физический прогон

Выберите новый output directory. Runner намеренно отказывается перезаписывать существующий directory:

```powershell
$runId = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssZ') + '-' + [guid]::NewGuid().ToString('N')
$output = Join-Path (Join-Path $evidenceRoot 'runs') $runId
& './tools/llama-native/bench/Invoke-BenchmarkLab.ps1' `
  -SuitePath $suitePath `
  -WorkerPath $workerPath `
  -OutputDirectory $output `
  -ExpectedGpuName 'RX 7800 XT' `
  -TimeoutMs 300000
```

Не снижайте `ExpectedGpuName` и не запускайте CPU result как RX 7800 XT baseline. `TimeoutMs` применяется к bounded wire operations, startup, generation, unload и stderr drain.

Methodology, зафиксированная runner:

- **cold:** отдельный новый worker process на каждую measured repetition; warmup выполняется в отдельных процессах. Это process-cold, не очистка OS file cache и не cold boot.
- **warm:** warmup turns и все measured repetitions проходят в одном resident worker process; process-level metrics поэтому имеют `n=1`, а turn-level — `n=repetitions`.
- Одинаковая sequence fixed prompts используется для всех tiers. Все repetitions входят в nearest-rank `median=p50` и `p95`; outliers не удаляются.
- TTFT — native worker `first_token_ms`, не end-to-end latency. Prefill tokens/s и device VRAM used помечены `derived`; native decode tokens/s и timings — `measured`.
- RAM — WorkingSet64/PeakWorkingSet64 worker process, не private/commit/system RAM. Steady RAM — median последних до 10 samples с интервалом 100 ms перед close stdin. Все samples сохраняются в per-process `raw/*-ram.csv`; буфер ограничен 100000 samples, переполнение явно останавливает run.
- VRAM — device-wide `gpu_total_bytes - gpu_free_bytes` из native metrics на loading/ready/metrics events. Peak — maximum всех samples; steady — nearest-rank median последних до 10 samples. Это не process-attributed VRAM.
- Unload — интервал от close worker stdin до process exit, включая process teardown, не только model free.
- Ready event должен подтвердить `backend=vulkan` и device name с `RX 7800 XT`; terminal error, nonzero exit code или mismatch устройства завершают run как FAIL, а не `MEASURED_COMPLETE`.

## 5. Сохранить evidence

Успешный или partial run должен содержать:

```text
benchmark-report.json       aggregated report for Performance Inspector
suite.used.json             exact versioned suite, включая prompts и pinned identity
raw/raw.jsonl               config/load/turn/vram/process/identity records
raw/*-ram.csv               per-process WorkingSet64/PeakWorkingSet64 samples
stderr/*.log                per-process native stderr
work/                       per-process rw working directories
```

- `MEASURED_COMPLETE` возможен только при полном фактическом coverage всех metrics. `MEASURED_PARTIAL` сохраняет фактическое `sampleCount/expectedCount`; unknown values остаются `null`, не нулями.
- При exception, timeout, hash mismatch или отсутствии report маркируйте прогон **FAIL/INCOMPLETE**, сохраняйте весь output directory и первый причинный log. Не переписывайте history и не выдавайте partial run за complete baseline.
- Не удаляйте raw records ради «чистого» результата. Выбросы описываются отдельно, но остаются в stats.

## 6. Импорт в Performance Inspector

1. Откройте Desktop → Performance Inspector → live metrics → **Показать**.
2. В **Benchmark Lab** выберите `benchmark-report.json` через **Импорт Benchmark Lab report**.
3. Проверьте source/worker SHA, OS build, PowerShell, WebView2, GPU/driver, workload, три tiers, cold/warm runs, `median / p95`, `n=sampleCount/expectedCount`, подписи `measured/derived` и «—» для unknown.
4. Импорт локальный: component не использует network, не запускает inference и не подменяет live telemetry.

Chromium fixture/screenshot доказывает только UI import synthetic report; это не physical Windows/WebView2 или GPU evidence.

## 7. Публикация результата

Приложите к issue/PR или другому одобренному владельцем evidence store exact `benchmark-report.json`, `suite.used.json`, `raw/raw.jsonl`, все `raw/*-ram.csv` и `stderr/*.log`, затем обновите [BENCHMARK_BASELINE_v0.1.21.md](../../../docs/quality/BENCHMARK_BASELINE_v0.1.21.md) прямыми ссылками. Запишите OS build, PowerShell 5.1, WebView2, CPU/RAM, GPU/driver, power/thermal/background load, source/worker/model hashes, repetitions, failures и outliers. Каждый новый прогон получает новый directory и новую запись; исторические raw logs не перезаписываются.
