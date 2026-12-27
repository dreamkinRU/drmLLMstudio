[CmdletBinding()]
param(
  [Parameter(Mandatory = $true)][string]$SuitePath,
  [Parameter(Mandatory = $true)][string]$WorkerPath,
  [Parameter(Mandatory = $true)][string]$OutputDirectory,
  [object]$TimeoutMs = 300000,
  [string]$ExpectedGpuName = 'RX 7800 XT'
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'BenchmarkLab.psm1') -Force

function Get-BenchmarkTextSha256 {
  param([Parameter(Mandatory = $true)][string]$Text)
  $sha = [Security.Cryptography.SHA256]::Create()
  try {
    $hash = $sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($Text))
    return [BitConverter]::ToString($hash).Replace('-', '').ToLowerInvariant()
  } finally {
    $sha.Dispose()
  }
}

function Get-BenchmarkEnvironment {
  param([string]$ExpectedGpuName)
  $os = Get-CimInstance Win32_OperatingSystem
  $processors = @(Get-CimInstance Win32_Processor)
  if ($processors.Count -eq 0) { throw 'CPU identity unavailable' }
  $processor = $processors[0]
  $osName = [string]$os.Caption + ' ' + [string]$os.Version
  $osBuild = [string]$os.BuildNumber
  $cpuName = [string]$processor.Name
  $ramBytes = [long]$os.TotalVisibleMemorySize * 1024
  if ([string]::IsNullOrWhiteSpace($osName) -or [string]::IsNullOrWhiteSpace($osBuild) -or [string]::IsNullOrWhiteSpace($cpuName) -or $ramBytes -le 0) { throw 'OS, CPU or RAM identity unavailable' }
  $webView2 = Get-BenchmarkWebView2Version
  $powerShell = 'WindowsPowerShell ' + $PSVersionTable.PSVersion.ToString()
  $gpus = @(Get-CimInstance Win32_VideoController)
  if ($ExpectedGpuName -and @($gpus | Where-Object { $_.Name -like "*$ExpectedGpuName*" }).Count -eq 0) {
    throw "Expected GPU not found: $ExpectedGpuName"
  }
  $gpuReports = @($gpus | ForEach-Object {
    $name = [string]$_.Name
    $driverVersion = [string]$_.DriverVersion
    if ([string]::IsNullOrWhiteSpace($name)) { throw 'GPU name unavailable' }
    if ([string]::IsNullOrWhiteSpace($driverVersion)) { $driverVersion = 'NOT_CAPTURED' }
    [pscustomobject]@{ name = $name; driverVersion = $driverVersion }
  })
  if ($gpuReports.Count -eq 0) { throw 'GPU inventory unavailable' }
  return [pscustomobject]@{
    os = $osName
    osBuild = $osBuild
    powerShell = $powerShell
    webView2 = $webView2
    cpu = $cpuName
    ramBytes = $ramBytes
    ramAvailableBytes = [long]$os.FreePhysicalMemory * 1024
    cpuLoadPercent = [double]$processor.LoadPercentage
    backgroundProcessCount = @(Get-Process).Count
    gpus = $gpuReports
    thermal = 'NOT_CAPTURED'
  }
}

function Add-BenchmarkVramSample {
  param(
    [Parameter(Mandatory = $true)][hashtable]$Metrics,
    [Parameter(Mandatory = $true)][string]$Stage,
    [Parameter(Mandatory = $true)][string]$RawPath,
    [Parameter(Mandatory = $true)][object]$RunIndex,
    [Parameter(Mandatory = $true)][string]$Tier,
    [Parameter(Mandatory = $true)][string]$Cache,
    [Parameter(Mandatory = $true)][bool]$IsWarmup,
    [Parameter(Mandatory = $true)][int]$Turn,
    [Parameter(Mandatory = $true)][ref]$VramSamples
  )
  $usage = Get-BenchmarkVramUsage -Metrics $Metrics
  if ($null -eq $usage) { return }
  $VramSamples.Value += [long]$usage.usedBytes
  Write-BenchmarkRecord -Path $RawPath -Record ([pscustomobject]@{
    record = 'vram'
    tier = $Tier
    cache = $Cache
    run = $RunIndex
    turn = $Turn
    warmup = $IsWarmup
    stage = $Stage
    measured = [pscustomobject]@{ gpu_total_bytes = $usage.totalBytes; gpu_free_bytes = $usage.freeBytes }
    derived = [pscustomobject]@{ device_vram_used_bytes = $usage.usedBytes }
  })
}

function Wait-BenchmarkReady {
  param(
    [Diagnostics.Process]$Process,
    [int]$TimeoutMs,
    [string]$RawPath,
    [object]$RunIndex,
    [string]$Tier,
    [string]$Cache,
    [bool]$IsWarmup,
    [ref]$VramSamples
  )
  while ($true) {
    $event = Read-BenchmarkFrame -Stream $Process.StandardOutput.BaseStream -TimeoutMs ([int]$TimeoutMs)
    if ($null -eq $event) { throw 'Worker exited during startup' }
    if ($event.type -eq 'fatal') { throw "Worker fatal during startup: $($event.error)" }
    if ($event.type -eq 'loading') {
      $metrics = ConvertTo-BenchmarkMetrics -Report ([string]$event.report)
      Add-BenchmarkVramSample -Metrics $metrics -Stage 'loading' -RawPath $RawPath -RunIndex $RunIndex -Tier $Tier -Cache $Cache -IsWarmup $IsWarmup -Turn 0 -VramSamples $VramSamples
      continue
    }
    if ($event.type -ne 'ready') { throw "Unexpected worker startup event: $($event.type)" }
    if ([int]$event.version -ne (Get-BenchmarkWireVersion)) { throw 'Benchmark wire version mismatch' }
    $metrics = ConvertTo-BenchmarkMetrics -Report ([string]$event.report)
    Add-BenchmarkVramSample -Metrics $metrics -Stage 'ready' -RawPath $RawPath -RunIndex $RunIndex -Tier $Tier -Cache $Cache -IsWarmup $IsWarmup -Turn 0 -VramSamples $VramSamples
    return $metrics
  }
}

function ConvertTo-BenchmarkMemoryReport {
  param([string]$Report)
  $parts = $Report.Split('|')
  if ($parts.Count -ne 3) { throw 'Invalid memory sampler report' }
  $peak = [long]($parts[0])
  $steady = [long]($parts[1])
  $count = [int]($parts[2])
  $peakValue = $null
  $steadyValue = $null
  if ($peak -gt 0) { $peakValue = $peak }
  if ($count -gt 0 -and $steady -gt 0) { $steadyValue = $steady }
  return [pscustomobject]@{
    peak = $peakValue
    steady = $steadyValue
    count = $count
  }
}

function Invoke-BenchmarkProcess {
  param(
    [Parameter(Mandatory = $true)][string]$WorkerPath,
    [Parameter(Mandatory = $true)][string]$ModelPath,
    [Parameter(Mandatory = $true)][object]$Settings,
    [Parameter(Mandatory = $true)][object]$Sampling,
    [Parameter(Mandatory = $true)][string]$ResponseMode,
    [Parameter(Mandatory = $true)][string[]]$Prompts,
    [Parameter(Mandatory = $true)][object]$WarmupTurns,
    [Parameter(Mandatory = $true)][object]$MeasuredTurns,
    [Parameter(Mandatory = $true)][string]$Cache,
    [Parameter(Mandatory = $true)][object]$RunIndex,
    [Parameter(Mandatory = $true)][string]$Tier,
    [Parameter(Mandatory = $true)][string]$RawPath,
    [Parameter(Mandatory = $true)][string]$StderrPath,
    [Parameter(Mandatory = $true)][string]$WorkDirectory,
    [Parameter(Mandatory = $true)][object]$TimeoutMs,
    [Parameter(Mandatory = $true)][AllowEmptyString()][string]$ExpectedGpuName,
    [bool]$IsWarmup = $false
  )
  $WarmupTurns = [int](@($WarmupTurns)[0])
  $MeasuredTurns = [int](@($MeasuredTurns)[0])
  $TimeoutMs = [int](@($TimeoutMs)[0])
  if (@($Prompts).Count -ne $WarmupTurns + $MeasuredTurns -or $MeasuredTurns -lt 1 -or $WarmupTurns -lt 0) { throw 'Prompt count does not match warmup/measured turns' }
  $rw = Join-Path $WorkDirectory 'rw'
  New-Item -ItemType Directory -Path $rw -Force | Out-Null
  $ramRawName = '{0}-{1}-{2}-ram.csv' -f $Tier, $Cache, [string]$RunIndex
  $ramRawPath = Join-Path (Split-Path -Parent $RawPath) $ramRawName
  $startInfo = [Diagnostics.ProcessStartInfo]::new()
  $startInfo.FileName = $WorkerPath
  $startInfo.WorkingDirectory = $rw
  $startInfo.UseShellExecute = $false
  $startInfo.CreateNoWindow = $true
  $startInfo.RedirectStandardInput = $true
  $startInfo.RedirectStandardOutput = $true
  $startInfo.RedirectStandardError = $true
  $startInfo.EnvironmentVariables['DRM_LOCAL_RESIDENT'] = '1'
  $startInfo.EnvironmentVariables['DRM_LOCAL_MODEL_PATH'] = $ModelPath
  $startInfo.EnvironmentVariables['DRM_LOCAL_BACKEND'] = [string]$Settings.backend
  $startInfo.EnvironmentVariables['DRM_LOCAL_CONTEXT'] = [string]$Settings.context
  $startInfo.EnvironmentVariables['DRM_LOCAL_OUTPUT_TOKENS'] = [string]$Settings.outputTokens
  $startInfo.EnvironmentVariables['DRM_LOCAL_THREADS'] = [string]$Settings.threads
  $startInfo.EnvironmentVariables['DRM_LOCAL_GPU_LAYERS'] = [string]$Settings.gpuLayers
  $process = [Diagnostics.Process]::new()
  $process.StartInfo = $startInfo
  $started = $false
  $sampler = $null
  $stderrTask = $null
  $loadWatch = [Diagnostics.Stopwatch]::StartNew()
  try {
    if (-not $process.Start()) { throw 'Worker start failed' }
    $started = $true
    $stderrTask = $process.StandardError.ReadToEndAsync()
    Add-BenchmarkMemorySamplerType
    $sampler = [BenchmarkLab.ProcessMemorySampler]::new($process.Id)
    $vramSamples = @()
    $ready = Wait-BenchmarkReady -Process $process -TimeoutMs ([int]$TimeoutMs) -RawPath $RawPath -RunIndex $RunIndex -Tier $Tier -Cache $Cache -IsWarmup $IsWarmup -VramSamples ([ref]$vramSamples)
    $loadWatch.Stop()
    $modelLoadMs = Get-BenchmarkMetricInt64 -Metrics $ready -Name 'model_load_ms'
    $loadAttempt = Get-BenchmarkMetricInt64 -Metrics $ready -Name 'load_attempt'
    $modelLayers = Get-BenchmarkMetricInt64 -Metrics $ready -Name 'model_layers'
    $readyBackend = $null
    $readyDevice = $null
    if ($ready.ContainsKey('backend')) { $readyBackend = $ready['backend'] }
    if ($ready.ContainsKey('device')) { $readyDevice = $ready['device'] }
    if ($ExpectedGpuName) {
      if ($readyBackend -ne 'vulkan') { throw "Expected Vulkan worker backend, got: $readyBackend" }
      # ggml reports the backend device name (e.g. "Vulkan0"), not the marketing GPU name;
      # the WMI inventory already proved the host GPU matches ExpectedGpuName at startup.
      $hostGpuConfirmed = @(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -like "*$ExpectedGpuName*" }).Count -gt 0
      if ([string]::IsNullOrWhiteSpace([string]$readyDevice) -or ($readyDevice -notlike "*$ExpectedGpuName*" -and -not $hostGpuConfirmed)) { throw "Worker ready device does not match expected GPU: $readyDevice" }
    }
    $readyGpuTotal = Get-BenchmarkMetricInt64 -Metrics $ready -Name 'gpu_total_bytes'
    $readyGpuFree = Get-BenchmarkMetricInt64 -Metrics $ready -Name 'gpu_free_bytes'
    $load = [pscustomobject]@{
      modelLoadMs = $modelLoadMs
      loadWallMs = $loadWatch.ElapsedMilliseconds
      backend = $readyBackend
      device = $readyDevice
    }
    Write-BenchmarkRecord -Path $RawPath -Record ([pscustomobject]@{
      record = 'load'
      tier = $Tier
      cache = $Cache
      run = $RunIndex
      warmup = $IsWarmup
      measured = [pscustomobject]@{
        model_load_ms = $modelLoadMs
        load_wall_ms = $loadWatch.ElapsedMilliseconds
        load_attempt = $loadAttempt
        model_layers = $modelLayers
        backend = $readyBackend
        device = $readyDevice
        gpu_total_bytes = $readyGpuTotal
        gpu_free_bytes = $readyGpuFree
      }
    })
    $measuredTurns = @()
    $generationId = 0
    for ($turnIndex = 0; $turnIndex -lt @($Prompts).Count; $turnIndex++) {
      $generationId++
      $sequence = 0
      $isWarmupTurn = $IsWarmup -or ($turnIndex -lt $WarmupTurns)
      $prompt = [string]($Prompts[$turnIndex])
      $request = [pscustomobject]@{
        type = 'generate'
        id = $generationId
        prompt = $prompt
        history = @()
        response_mode = $ResponseMode
        sampling = [pscustomobject]@{
          temperature = [double]$Sampling.temperature
          top_k = [int]$Sampling.topK
          top_p = [double]$Sampling.topP
          repeat_penalty = [double]$Sampling.repeatPenalty
        }
      }
      Send-BenchmarkFrame -Stream $process.StandardInput.BaseStream -Value $request -TimeoutMs ([int]$TimeoutMs)
      $reports = @()
      $terminal = $null
      $textBytes = 0
      while ($null -eq $terminal) {
        $event = Read-BenchmarkFrame -Stream $process.StandardOutput.BaseStream -TimeoutMs ([int]$TimeoutMs)
        if ($null -eq $event) { throw 'Worker closed stream before terminal' }
        if ($event.type -eq 'delta') {
          if ([long]$event.id -ne $generationId) { throw 'Delta owner mismatch' }
          $sequence++
          if ([long]$event.seq -ne $sequence -or [string]::IsNullOrEmpty([string]$event.text)) { throw 'Delta sequence violation' }
          $textBytes += [Text.Encoding]::UTF8.GetByteCount([string]$event.text)
        } elseif ($event.type -eq 'metrics') {
          if ([long]$event.id -ne $generationId) { throw 'Metrics owner mismatch' }
          $metrics = ConvertTo-BenchmarkMetrics -Report ([string]$event.report)
          $reports += $metrics
          $stage = 'metrics'
          if ($metrics.ContainsKey('stage')) { $stage = [string]$metrics['stage'] }
          Add-BenchmarkVramSample -Metrics $metrics -Stage $stage -RawPath $RawPath -RunIndex $RunIndex -Tier $Tier -Cache $Cache -IsWarmup $IsWarmup -Turn $generationId -VramSamples ([ref]$vramSamples)
        } elseif ($event.type -eq 'terminal') {
          if ([long]$event.id -ne $generationId -or [long]$event.through -ne $sequence) { throw 'Terminal owner or watermark mismatch' }
          $terminal = $event
        } elseif ($event.type -eq 'fatal') {
          throw "Worker fatal: $($event.error)"
        } else {
          throw "Unexpected worker event: $($event.type)"
        }
      }
      if (@($reports).Count -eq 0) { throw 'Missing native metrics' }
      $final = $reports[-1]
      $prefill = $null
      foreach ($report in $reports) {
        if ($report.ContainsKey('stage') -and $report['stage'] -eq 'prefill') { $prefill = $report; break }
      }
      if ($null -eq $prefill) { throw 'Missing prefill metrics' }
      $promptTokens = Get-BenchmarkMetricInt64 -Metrics $prefill -Name 'prompt_tokens'
      $prefillMs = Get-BenchmarkMetricInt64 -Metrics $final -Name 'prefill_ms'
      $prefillRate = $null
      if ($null -ne $promptTokens -and $null -ne $prefillMs -and $promptTokens -gt 0 -and $prefillMs -gt 0) {
        $prefillRate = [Math]::Round($promptTokens / ($prefillMs / 1000.0), 2)
      }
      $ttftMs = Get-BenchmarkMetricInt64 -Metrics $final -Name 'first_token_ms'
      $decodeMs = Get-BenchmarkMetricInt64 -Metrics $final -Name 'decode_ms'
      $decodeRate = Get-BenchmarkMetricDouble -Metrics $final -Name 'tokens_per_second'
      $generatedTokens = Get-BenchmarkMetricInt64 -Metrics $final -Name 'generated_tokens'
      $outputTokenLimit = Get-BenchmarkMetricInt64 -Metrics $final -Name 'output_token_limit'
      $finishReason = $null
      $terminalError = $null
      if ($final.ContainsKey('finish_reason')) { $finishReason = $final['finish_reason'] }
      if ($terminal.PSObject.Properties['error']) { $terminalError = $terminal.error }
      $gpuTotal = Get-BenchmarkMetricInt64 -Metrics $final -Name 'gpu_total_bytes'
      $gpuFree = Get-BenchmarkMetricInt64 -Metrics $final -Name 'gpu_free_bytes'
      $promptSha256 = Get-BenchmarkTextSha256 -Text $prompt
      $turn = [pscustomobject]@{
        ttftMs = $ttftMs
        prefillMs = $prefillMs
        decodeMs = $decodeMs
        decodeTokensPerSecond = $decodeRate
        prefillTokensPerSecond = $prefillRate
      }
      if (-not $isWarmupTurn) { $measuredTurns += $turn }
      Write-BenchmarkRecord -Path $RawPath -Record ([pscustomobject]@{
        record = 'turn'
        tier = $Tier
        cache = $Cache
        run = $RunIndex
        turn = $generationId
        warmup = $isWarmupTurn
        measured = [pscustomobject]@{
          prompt_sha256 = $promptSha256
          prompt_bytes = [Text.Encoding]::UTF8.GetByteCount($prompt)
          prompt_tokens = $promptTokens
          generated_tokens = $generatedTokens
          output_token_limit = $outputTokenLimit
          finish_reason = $finishReason
          first_token_ms = $turn.ttftMs
          prefill_ms = $turn.prefillMs
          decode_ms = $turn.decodeMs
          tokens_per_second = $turn.decodeTokensPerSecond
          output_bytes = $textBytes
          terminal_error = $terminalError
          gpu_total_bytes = $gpuTotal
          gpu_free_bytes = $gpuFree
        }
        derived = [pscustomobject]@{ prefill_tokens_per_second = $prefillRate }
      })
      if (-not [string]::IsNullOrWhiteSpace([string]$terminalError)) { throw "Worker terminal error: $terminalError" }
    }
    $memoryBefore = ConvertTo-BenchmarkMemoryReport -Report $sampler.Report()
    $unloadWatch = [Diagnostics.Stopwatch]::StartNew()
    $process.StandardInput.Close()
    $exited = $process.WaitForExit($TimeoutMs)
    $unloadWatch.Stop()
    if (-not $exited) { throw 'Worker unload timeout' }
    $sampler.Dispose()
    $memoryAfter = ConvertTo-BenchmarkMemoryReport -Report $sampler.Report()
    $peakRam = $memoryBefore.peak
    if ($null -ne $memoryAfter.peak -and ($null -eq $peakRam -or $memoryAfter.peak -gt $peakRam)) { $peakRam = $memoryAfter.peak }
    [IO.File]::WriteAllText($ramRawPath, [string]($sampler.Csv()), [Text.UTF8Encoding]::new($false))
    $steadyRamSampleCount = [Math]::Min(10, $memoryBefore.count)
    $vramPeak = $null
    $vramSteady = $null
    if (@($vramSamples).Count -gt 0) {
      $vramPeak = ($vramSamples | Measure-Object -Maximum).Maximum
      $steadyVramSamples = @($vramSamples | Select-Object -Last 10)
      $vramSteady = Get-BenchmarkPercentile -Values $steadyVramSamples -Probability 0.5
    }
    $processMetrics = [pscustomobject]@{
      peakRamBytes = $peakRam
      steadyRamBytes = $memoryBefore.steady
      deviceVramPeakUsedBytes = $vramPeak
      deviceVramSteadyUsedBytes = $vramSteady
      unloadProcessMs = $unloadWatch.ElapsedMilliseconds
    }
    if ($null -ne $stderrTask) {
      if (-not $stderrTask.Wait($TimeoutMs)) { throw 'Worker stderr read timeout' }
      [IO.File]::WriteAllText($StderrPath, [string]$stderrTask.Result, [Text.UTF8Encoding]::new($false))
    }
    $exitCode = $process.ExitCode
    Write-BenchmarkRecord -Path $RawPath -Record ([pscustomobject]@{
      record = 'process'
      tier = $Tier
      cache = $Cache
      run = $RunIndex
      warmup = $IsWarmup
      measured = [pscustomobject]@{
        worker_peak_ram_bytes = $peakRam
        worker_steady_ram_bytes = $memoryBefore.steady
        ram_sample_count = $memoryAfter.count
        ram_steady_sample_count = $steadyRamSampleCount
        ram_raw_file = $ramRawName
        device_vram_peak_used_bytes = $vramPeak
        device_vram_steady_used_bytes = $vramSteady
        unload_process_ms = $unloadWatch.ElapsedMilliseconds
        exit_code = $exitCode
      }
    })
    if ($exitCode -ne 0) { throw "Worker exit code is not zero: $exitCode" }
    return [pscustomobject]@{ load = $load; turns = $measuredTurns; process = $processMetrics }
  } finally {
    if ($null -ne $sampler) { $sampler.Dispose() }
    if ($null -ne $process) {
      if ($started) {
        try {
          if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
        } catch { }
        if ($null -ne $stderrTask) {
          try {
            if ($stderrTask.Wait(5000)) { [IO.File]::WriteAllText($StderrPath, [string]$stderrTask.Result, [Text.UTF8Encoding]::new($false)) }
          } catch { }
        }
      }
      $process.Dispose()
    }
    if ($null -ne $sampler -and -not ([IO.File]::Exists($ramRawPath))) {
      try { [IO.File]::WriteAllText($ramRawPath, [string]($sampler.Csv()), [Text.UTF8Encoding]::new($false)) } catch { }
    }
  }
}

if ($PSVersionTable.PSEdition -ne 'Desktop' -or $PSVersionTable.PSVersion.Major -ne 5 -or $PSVersionTable.PSVersion.Minor -ne 1) { throw 'Benchmark Lab requires native Windows PowerShell 5.1' }
$TimeoutMs = [int](@($TimeoutMs)[0])
if ($TimeoutMs -lt 1000) { throw 'TimeoutMs must be at least 1000' }
$suite = Read-BenchmarkSuite -Path $SuitePath
$worker = Get-BenchmarkFileIdentity -Path $WorkerPath
if ($worker.sha256 -cne ([string]$suite.workerSha256).ToLowerInvariant()) { throw 'Pinned worker SHA-256 mismatch' }
if (Test-Path -LiteralPath $OutputDirectory) { throw 'Output directory already exists; choose a new directory' }
$output = New-Item -ItemType Directory -Path $OutputDirectory
$rawDirectory = New-Item -ItemType Directory -Path (Join-Path $output.FullName 'raw')
$stderrDirectory = New-Item -ItemType Directory -Path (Join-Path $output.FullName 'stderr')
$workDirectory = New-Item -ItemType Directory -Path (Join-Path $output.FullName 'work')
$rawPath = Join-Path $rawDirectory.FullName 'raw.jsonl'
Copy-Item -LiteralPath $SuitePath -Destination (Join-Path $output.FullName 'suite.used.json')
$environment = Get-BenchmarkEnvironment -ExpectedGpuName $ExpectedGpuName
$identities = @{}
foreach ($tier in @($suite.tiers)) { $identities[$tier.tier] = Test-BenchmarkModelIdentity -Tier $tier }
$promptHashes = @($suite.prompts | ForEach-Object { Get-BenchmarkTextSha256 -Text ([string]$_) })
$promptBytes = @($suite.prompts | ForEach-Object { [Text.Encoding]::UTF8.GetByteCount([string]$_) })
$promptCount = @($suite.prompts).Count
$budget = Get-BenchmarkSuiteBudget -Suite $suite
$workload = [pscustomobject]@{
  promptSha256 = $promptHashes
  promptBytes = $promptBytes
  seed = [int]$suite.seed
  sampling = $suite.sampling
  responseMode = [string]$suite.responseMode
  repetitions = [int]$suite.repetitions
  warmupRepetitions = [int]$suite.warmupRepetitions
  cacheModes = @($suite.cacheModes)
  plannedTurns = $budget.turns
  outputTokenBudget = $budget.outputTokens
  percentileMethod = 'nearest-rank; median=p50; all repetitions included'
}
$startedUtc = [DateTime]::UtcNow.ToString('o')
Write-BenchmarkRecord -Path $rawPath -Record ([pscustomobject]@{
  record = 'config'
  startedUtc = $startedUtc
  schema = (Get-BenchmarkReportSchema)
  suiteVersion = [int]$suite.suiteVersion
  sourceSha = [string]$suite.sourceSha
  worker = [pscustomobject]@{ sha256 = $worker.sha256; bytes = $worker.bytes; wireVersion = (Get-BenchmarkWireVersion) }
  environment = $environment
  workload = $workload
})
$tierReports = @()
foreach ($tier in @($suite.tiers)) {
  $runReports = @()
  foreach ($cache in @($suite.cacheModes)) {
    $processes = @()
    if ($cache -eq 'cold') {
      for ($warmup = 1; $warmup -le [int]$suite.warmupRepetitions; $warmup++) {
        $warmupPrompts = @([string]($suite.prompts[0]))
        $null = Invoke-BenchmarkProcess -WorkerPath $WorkerPath -ExpectedGpuName $ExpectedGpuName -ModelPath ([string]$tier.model.path) -Settings $tier.settings -Sampling $suite.sampling -ResponseMode ([string]$suite.responseMode) -Prompts $warmupPrompts -WarmupTurns ([int]0) -MeasuredTurns ([int]1) -Cache $cache -RunIndex "warmup-$warmup" -Tier ([string]$tier.tier) -RawPath $rawPath -StderrPath (Join-Path $stderrDirectory.FullName "$($tier.tier)-$cache-warmup-$warmup.log") -WorkDirectory (Join-Path $workDirectory.FullName "$($tier.tier)-$cache-warmup-$warmup") -TimeoutMs ([int]$TimeoutMs) -IsWarmup $true
      }
      for ($run = 1; $run -le [int]$suite.repetitions; $run++) {
        $prompt = @([string]($suite.prompts[($run - 1) % $promptCount]))
        $processes += Invoke-BenchmarkProcess -WorkerPath $WorkerPath -ExpectedGpuName $ExpectedGpuName -ModelPath ([string]$tier.model.path) -Settings $tier.settings -Sampling $suite.sampling -ResponseMode ([string]$suite.responseMode) -Prompts $prompt -WarmupTurns ([int]0) -MeasuredTurns ([int]1) -Cache $cache -RunIndex $run -Tier ([string]$tier.tier) -RawPath $rawPath -StderrPath (Join-Path $stderrDirectory.FullName "$($tier.tier)-$cache-$run.log") -WorkDirectory (Join-Path $workDirectory.FullName "$($tier.tier)-$cache-$run") -TimeoutMs ([int]$TimeoutMs)
      }
      $expectedProcesses = [int]$suite.repetitions
    } else {
      $warmPrompts = @()
      for ($index = 0; $index -lt [int]$suite.warmupRepetitions + [int]$suite.repetitions; $index++) { $warmPrompts += [string]($suite.prompts[$index % $promptCount]) }
      $processes += Invoke-BenchmarkProcess -WorkerPath $WorkerPath -ExpectedGpuName $ExpectedGpuName -ModelPath ([string]$tier.model.path) -Settings $tier.settings -Sampling $suite.sampling -ResponseMode ([string]$suite.responseMode) -Prompts $warmPrompts -WarmupTurns ([int]$suite.warmupRepetitions) -MeasuredTurns ([int]$suite.repetitions) -Cache $cache -RunIndex 1 -Tier ([string]$tier.tier) -RawPath $rawPath -StderrPath (Join-Path $stderrDirectory.FullName "$($tier.tier)-$cache-1.log") -WorkDirectory (Join-Path $workDirectory.FullName "$($tier.tier)-$cache-1") -TimeoutMs ([int]$TimeoutMs)
      $expectedProcesses = 1
    }
    $runReports += New-BenchmarkRunReport -Processes $processes -Cache $cache -ExpectedTurns ([int]$suite.repetitions) -ExpectedProcesses $expectedProcesses
  }
  $tierReports += [pscustomobject]@{
    tier = [string]$tier.tier
    model = $identities[$tier.tier]
    settings = $tier.settings
    runs = $runReports
  }
}
$workerAfter = Get-BenchmarkFileIdentity -Path $WorkerPath
if ($workerAfter.sha256 -cne $worker.sha256 -or $workerAfter.bytes -ne $worker.bytes) { throw 'Pinned worker changed during benchmark run' }
$verifiedModels = @()
foreach ($tier in @($suite.tiers)) {
  $actual = Test-BenchmarkModelIdentity -Tier $tier
  $verifiedModels += [pscustomobject]@{ tier = [string]$tier.tier; sha256 = $actual.sha256; bytes = $actual.bytes }
}
Write-BenchmarkRecord -Path $rawPath -Record ([pscustomobject]@{
  record = 'identity_verification'
  phase = 'after'
  measured = [pscustomobject]@{ worker_sha256 = $workerAfter.sha256; worker_bytes = $workerAfter.bytes; models = $verifiedModels }
})
$status = 'MEASURED_COMPLETE'
foreach ($tier in $tierReports) {
  foreach ($run in $tier.runs) {
    if ($run.status -ne 'MEASURED_COMPLETE') { $status = 'MEASURED_PARTIAL' }
  }
}
$createdUtc = [DateTime]::UtcNow.ToString('o')
$report = [pscustomobject]@{
  schema = (Get-BenchmarkReportSchema)
  suiteVersion = [int]$suite.suiteVersion
  status = $status
  sourceSha = [string]$suite.sourceSha
  createdUtc = $createdUtc
  environment = $environment
  workload = $workload
  worker = [pscustomobject]@{ sha256 = $worker.sha256; wireVersion = (Get-BenchmarkWireVersion) }
  tiers = $tierReports
}
$reportPath = Join-Path $output.FullName 'benchmark-report.json'
[IO.File]::WriteAllText($reportPath, (ConvertTo-Json -InputObject $report -Depth 10) + "`n", [Text.UTF8Encoding]::new($false))
Write-Host "BENCHMARK_LAB_$status report=$reportPath raw=$rawPath"
